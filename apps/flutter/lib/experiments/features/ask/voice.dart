import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../books.dart';

class VoiceSample extends StatefulWidget {
  const VoiceSample(
    this.d,
    this.close,
    this.hear, {
    super.key,
    this.prompt = question,
    this.muted = false,
  });
  final String prompt;
  final bool muted;
  final Display d;
  final VoidCallback close, hear;
  @override
  State<VoiceSample> createState() => _VoiceSampleState();
}

class _VoiceSampleState extends State<VoiceSample>
    with SingleTickerProviderStateMixin {
  late final AnimationController phase = AnimationController(
    vsync: this,
    duration: const Duration(seconds: 3),
  );
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (MediaQuery.disableAnimationsOf(context)) {
      phase.stop();
    } else {
      phase.repeat();
    }
  }

  @override
  void dispose() {
    phase.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tv = widget.d.couch;
    return ColoredBox(
      color: base,
      child: Center(
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              text('Voice sample  ·  Mic off', tv ? 25 : 16, color: gold),
              gap(20),
              text(
                widget.prompt,
                tv ? 58 : 31,
                book: true,
                align: TextAlign.center,
              ),
              gap(36),
              AnimatedBuilder(
                animation: phase,
                builder: (c, _) => Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    for (int i = 0; i < 37; i++)
                      Container(
                        width: tv ? 9 : 4,
                        margin: EdgeInsets.symmetric(horizontal: tv ? 5 : 2),
                        decoration: pane(
                          fill: Color.lerp(gold, white, i / 37)!,
                        ),
                        height:
                            (tv ? 180 : 96) *
                            (.04 +
                                math.sin(i / 36 * math.pi) *
                                    (.45 +
                                        .4 *
                                            math.sin(
                                              i * .45 +
                                                  phase.value * math.pi * 2,
                                            ))),
                      ),
                  ],
                ),
              ),
              gap(36),
              Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  circle(
                    'End voice',
                    Icons.close,
                    widget.close,
                    size: tv ? 70 : 46,
                  ),
                  gap(12),
                  if (!widget.muted)
                    action(
                      'Show answer',
                      Icons.graphic_eq,
                      widget.hear,
                      primary: true,
                      tv: tv,
                      first: true,
                    ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}
