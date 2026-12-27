import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/phone_transport.dart';
import '../sound_room.dart';

class SoundCapsule extends StatelessWidget {
  const SoundCapsule({
    required this.label,
    required this.open,
    required this.picture,
    required this.runs,
    required this.press,
    required this.turn,
    this.before = 12,
    super.key,
  });
  final String label, press;
  final VoidCallback open, turn;
  final Widget picture;
  final bool runs;
  final double before;

  @override
  Widget build(BuildContext context) => SoundControl(
    child: GlassSurface(
      child: SizedBox(
        height: 46,
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Press(
              label,
              open,
              Padding(
                padding: EdgeInsetsDirectional.only(start: before, end: 1),
                child: SizedBox(height: 46, child: Center(child: picture)),
              ),
              grow: false,
            ),
            SizedBox(
              width: 42,
              child: OverflowBox(
                maxWidth: 48,
                child: PhoneTransport(
                  press,
                  runs ? TransportMark.pause : TransportMark.play,
                  turn,
                  mini: true,
                  size: 19,
                ),
              ),
            ),
          ],
        ),
      ),
    ),
  );
}
