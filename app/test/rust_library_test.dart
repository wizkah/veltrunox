import 'package:flutter_test/flutter_test.dart';
import 'package:veltrunox_app/platform/rust_library_native.dart';

void main() {
  test(
    'on Windows the library of the client core lies next to the program',
    () {
      expect(
        rustLibraryPath('/programs/Veltrunox.exe', windows: true),
        r'/programs\veltrunox_client_bridge.dll',
      );
    },
  );

  test('on macOS it lies in the frameworks of the bundle', () {
    expect(
      rustLibraryPath(
        '/Veltrunox.app/Contents/MacOS/Veltrunox',
        windows: false,
      ),
      '/Veltrunox.app/Contents/Frameworks/libveltrunox_client_bridge.dylib',
    );
  });
}
