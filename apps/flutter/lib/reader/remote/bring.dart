import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../corners/room.dart';
import '../i18n/language.dart';

class BringHere extends StatelessWidget {
  const BringHere(this.run, {required this.leaving, super.key});
  final VoidCallback run;
  final bool leaving;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), w = context.words;
    final label = d.mobile
        ? w.remoteContinue
        : d.name == 'web'
        ? w.tvRemoteReadOnDevice
        : w.tvRemoteReadOnTablet;
    return GlassSurface(
      child: Press(
        label,
        run,
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 18),
          child: SizedBox(
            height: CornerRoom.size,
            child: Center(
              widthFactor: 1,
              child: FittedBox(
                fit: BoxFit.scaleDown,
                child: Text(
                  label,
                  maxLines: 1,
                  style: type(
                    16,
                    weight: FontWeight.w600,
                    color: Tones.of(
                      context,
                    ).ink.withValues(alpha: leaving ? .5 : 1),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
