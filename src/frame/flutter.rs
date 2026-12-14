//! Ownership rules for frames from Flutter apps. The AOT snapshot holds the app's Dart code
//! alongside the Dart SDK, the Flutter framework and dependencies (shared by Android and Cocoa);
//! on Cocoa the engine ships as its own framework.

use std::sync::LazyLock;

use regex::Regex;

use super::Frame;

/// Dart sources compiled into the app's AOT snapshot that aren't the application's own code: the
/// Dart SDK, the Flutter framework, the Sentry SDK and pub-cache dependencies. DWARF uses script
/// URLs by default (`dart:`, `package:`) and file paths with `--resolve-dwarf-paths`. Third-party
/// `package:` URLs can't be told apart from the application's own packages, so only known SDK
/// packages are matched in that form.
static DART_FRAMEWORK_SOURCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(?:dart:|package:(?:flutter|sentry|sentry_flutter)/)",
        r"|^lib/ui/(?:hooks|platform_dispatcher)\.dart$",
        r"|(?:^|[/\\])(?:third_party[/\\]dart[/\\]sdk[/\\]lib|packages[/\\]flutter[/\\]lib",
        r"|\.pub-cache|Pub[/\\]Cache)[/\\]",
    ))
    .unwrap()
});

/// Name prefixes the Dart VM gives generated code in AOT snapshots: VM stubs, allocation stubs
/// and type-testing stubs (`SnapshotTextObjectNamer::AddNonUniqueNameFor` in
/// `runtime/vm/image_snapshot.cc`).
const DART_VM_STUB_PREFIXES: &[&str] = &["stub ", "new ", "assert type is "];

/// Whether the frame's source is Dart code that isn't the application's own.
pub(super) fn has_dart_framework_source(frame: &Frame) -> bool {
    [frame.path.as_deref(), frame.file.as_deref()]
        .into_iter()
        .flatten()
        // Library URIs such as `dart:async` have no `.dart` suffix.
        .filter(|source| source.ends_with(".dart") || source.starts_with("dart:"))
        .any(|source| DART_FRAMEWORK_SOURCE.is_match(source))
}

/// Whether the frame is code the Dart VM generated in the AOT snapshot. Stubs are named but have
/// no source information. Dart also names constructors `new <Class>`, and those have source.
pub(super) fn is_dart_vm_stub(frame: &Frame) -> bool {
    let has_source = [frame.path.as_deref(), frame.file.as_deref()]
        .into_iter()
        .flatten()
        .any(|source| !source.is_empty());
    !has_source
        && frame
            .symbol
            .as_deref()
            .filter(|symbol| !symbol.is_empty())
            .or(frame.function.as_deref())
            .is_some_and(|name| {
                DART_VM_STUB_PREFIXES
                    .iter()
                    .any(|prefix| name.starts_with(prefix))
            })
}

/// Whether a Cocoa frame belongs to the Flutter engine or non-app Dart code.
pub(super) fn is_cocoa_system_frame(
    frame: &Frame,
    package: &str,
    is_flutter_profile: bool,
) -> bool {
    match cocoa_framework_executable(package) {
        // The engine is never user code, whichever SDK sent the profile (e.g. add-to-app
        // hosts that initialize sentry-cocoa directly).
        Some("Flutter" | "FlutterMacOS") => true,
        // App.framework holds the app's Dart code alongside the Dart runtime and framework code.
        Some("App") => {
            is_flutter_profile && (has_dart_framework_source(frame) || is_dart_vm_stub(frame))
        }
        _ => false,
    }
}

fn cocoa_framework_executable(package: &str) -> Option<&str> {
    let mut components = package.rsplit('/');
    let executable = components.next()?;
    // A framework executable sits directly in the bundle or under Versions/<version>.
    let parent = components.next()?;
    let matches = parent.strip_suffix(".framework") == Some(executable)
        || (components.next() == Some("Versions")
            && components.next()?.strip_suffix(".framework") == Some(executable));
    matches.then_some(executable)
}

#[cfg(test)]
mod tests {
    use super::Frame;

    const APP: &str = "/Demo.app/Frameworks/App.framework/App";

    fn frame(package: &str) -> Frame {
        Frame {
            package: Some(package.into()),
            ..Default::default()
        }
    }

    fn assert_in_app(mut frame: Frame, expected: bool) {
        frame.normalize("cocoa", Some("sentry.cocoa.flutter"));
        assert_eq!(frame.in_app, Some(expected), "{frame:?}");
    }

    #[test]
    fn cocoa_flutter_engine_ownership() {
        for (package, in_app) in [
            (
                "/Demo.app/Contents/Frameworks/FlutterMacOS.framework/Versions/A/FlutterMacOS",
                false,
            ),
            (
                "/Demo.app/Contents/Frameworks/FlutterMacOS.framework/FlutterMacOS",
                false,
            ),
            (APP, true),
            ("/Demo.app/Contents/MacOS/FlutterMacOS", true),
            ("/Demo.app/Frameworks/Other.framework/Flutter", true),
            ("/Demo.app/Frameworks/Flutter.framework/Other", true),
        ] {
            assert_in_app(frame(package), in_app);
        }
    }

    #[test]
    fn cocoa_dart_framework_source_ownership() {
        for (path, in_app) in [
            ("third_party/dart/sdk/lib/async/zone.dart", false),
            ("../../third_party/dart/sdk/lib/async/zone.dart", false),
            ("other_third_party/dart/sdk/lib/main.dart", true),
            ("dart:async/zone.dart", false),
            ("package:flutter/src/widgets/framework.dart", false),
            (
                "/sdk/flutter/packages/flutter/lib/src/widgets/framework.dart",
                false,
            ),
            ("packages/flutter/lib/src/replay/scheduler.dart", false),
            ("/demo/packages/flutter/example/lib/main.dart", true),
            (
                "/home/.pub-cache/hosted/pub.dev/provider-6.1.2/lib/src/provider.dart",
                false,
            ),
            ("lib/ui/hooks.dart", false),
            ("lib/ui/platform_dispatcher.dart", false),
            ("lib/ui/painting.dart", true),
            ("/demo/lib/ui/hooks.dart", true),
            ("package:flutter_bloc/src/bloc.dart", true),
            ("package:sentry/src/hub.dart", false),
            ("package:sentry_flutter/src/replay/scheduler.dart", false),
            ("package:sentry_flutter_example/main.dart", true),
        ] {
            let mut dart = frame(APP);
            dart.path = Some(path.into());
            assert_in_app(dart, in_app);
        }

        let mut file_only = frame(APP);
        file_only.file = Some("dart:async".into());
        assert_in_app(file_only, false);

        let mut runner = frame("/Demo.app/Runner");
        runner.path = Some("third_party/dart/sdk/lib/async/zone.dart".into());
        assert_in_app(runner, true);
    }

    #[test]
    fn cocoa_dart_vm_stub_ownership() {
        // Dart constructors share the allocation stub prefix but have source info.
        for (function, path, file, in_app) in [
            ("stub CallAutoScopeNative", None, None, false),
            ("stubHandler", None, None, true),
            ("assert type is List<int>", None, None, false),
            ("newsFeed", None, None, true),
            ("new MyWidget", None, None, false),
            ("new MyWidget", Some("/demo/lib/widget.dart"), None, true),
            ("new MyWidget", None, Some("widget.dart"), true),
            (
                "new Future.delayed",
                Some("third_party/dart/sdk/lib/async/future.dart"),
                None,
                false,
            ),
        ] {
            let mut dart = frame(APP);
            dart.function = Some(function.into());
            dart.path = path.map(str::to_owned);
            dart.file = file.map(str::to_owned);
            assert_in_app(dart, in_app);
        }

        let mac = "/Demo.app/Contents/Frameworks/App.framework/Versions/A/App";
        for (image, supplied, expected) in [
            (mac, None, false),
            (mac, Some(true), true),
            ("/Demo.app/Other.framework/App", None, true),
        ] {
            let mut stub = frame(image);
            stub.symbol = Some("stub CallToRuntime".into());
            stub.in_app = supplied;
            assert_in_app(stub, expected);
        }
    }
}
