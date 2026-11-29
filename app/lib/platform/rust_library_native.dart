import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';

import '../bridge/generated/frb_generated.dart';

Future<void> initRustLibrary() => RustLib.init(
  externalLibrary: ExternalLibrary.open(
    rustLibraryPath(Platform.resolvedExecutable, windows: Platform.isWindows),
  ),
);

/// Where the build puts the library of the client core, seen from [program].
String rustLibraryPath(String program, {required bool windows}) {
  final programFolder = File(program).parent;
  // Windows: next to the program.
  if (windows) {
    return '${programFolder.path}\\veltrunox_client_bridge.dll';
  }
  // macOS: <bundle>/Contents/MacOS/<program> lies next to Contents/Frameworks.
  return '${programFolder.parent.path}/Frameworks/'
      'libveltrunox_client_bridge.dylib';
}
