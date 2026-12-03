import 'package:material_ui/material_ui.dart';
import 'package:qr/qr.dart';

/// The logo in the middle of the code.
const _logo = 'assets/logo/veltrunox-mark.png';

/// The part of the code's side the logo covers. The highest error correction
/// recovers about 30 % of the code; the logo and its backing take far less.
const _logoShare = 0.22;

/// A QR code of [data] with the Veltrunox turtle in its middle, dark on white
/// with a quiet zone so that cameras read it on the dark surface.
class AddressQr extends StatelessWidget {
  AddressQr({required this.data, this.size = 240, super.key})
    : _image = QrImage(
        QrCode(
          payload: QrPayload.fromString(data),
          errorCorrectLevel: QrErrorCorrectLevel.high,
        ),
      );

  final String data;
  final double size;
  final QrImage _image;

  @override
  Widget build(BuildContext context) => Semantics(
    image: true,
    label: data,
    child: SizedBox.square(
      dimension: size,
      child: Stack(
        alignment: Alignment.center,
        children: [
          Positioned.fill(child: CustomPaint(painter: _QrPainter(_image))),
          Container(
            width: size * _logoShare,
            height: size * _logoShare,
            padding: EdgeInsets.all(size * 0.012),
            decoration: BoxDecoration(
              color: Colors.white,
              borderRadius: BorderRadius.circular(size * 0.03),
            ),
            child: Image.asset(_logo, fit: BoxFit.contain),
          ),
        ],
      ),
    ),
  );
}

class _QrPainter extends CustomPainter {
  _QrPainter(this.image);

  final QrImage image;

  /// The quiet zone around the code, in modules.
  static const _quiet = 4;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRect(Offset.zero & size, Paint()..color = Colors.white);
    final count = image.moduleCount;
    final module = size.shortestSide / (count + 2 * _quiet);
    final dark = Paint()
      ..color = Colors.black
      ..isAntiAlias = false;
    for (var row = 0; row < count; row++) {
      for (var col = 0; col < count; col++) {
        if (!image.isDark(row, col)) continue;
        canvas.drawRect(
          Rect.fromLTWH(
            (col + _quiet) * module,
            (row + _quiet) * module,
            // A hair wider so that neighbouring modules leave no seam.
            module + 0.5,
            module + 0.5,
          ),
          dark,
        );
      }
    }
  }

  @override
  bool shouldRepaint(_QrPainter oldDelegate) => oldDelegate.image != image;
}
