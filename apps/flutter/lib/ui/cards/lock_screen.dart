import 'package:material_ui/material_ui.dart';

import '../glass_surface.dart';
import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'jacket.dart';
import 'models.dart';
import 'shell.dart';
import 'vignette.dart';

class LockScreen extends StatelessWidget {
  const LockScreen({
    required this.scene,
    required this.time,
    required this.day,
    required this.cover,
    required this.title,
    required this.left,
    required this.progress,
    required this.playing,
    required this.question,
    required this.choices,
    required this.picked,
    required this.reply,
    required this.toggle,
    required this.pick,
    required this.open,
    super.key,
  });
  final Object? scene;
  final String time, day, cover, title, left, question, reply;
  final double progress;
  final bool playing;
  final List<Fields> choices;
  final int picked;
  final ValueChanged<bool> toggle;
  final ValueChanged<int> pick;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    return Stack(
      fit: StackFit.expand,
      children: [
        Vignette(scene),
        const DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              colors: [Color(0x40000000), Color(0x00000000), Color(0x99000000)],
              stops: [0, .4, 1],
            ),
          ),
        ),
        Padding(
          padding: EdgeInsets.fromLTRB(14, safe.top + 26, 14, safe.bottom + 16),
          child: Column(
            children: [
              Text(day, style: type(20, weight: FontWeight.w600)),
              Text(
                time,
                style: type(
                  92,
                  weight: FontWeight.w600,
                  tracking: -4,
                  height: 1.02,
                ),
              ),
              const Spacer(),
              Entrance(child: _recall(context)),
              const SizedBox(height: 12),
              Entrance(delay: 160, child: _playing(context)),
            ],
          ),
        ),
      ],
    );
  }

  Widget _glass(Widget child) => GlassSurface(
    radius: 28,
    overArtwork: true,
    child: Padding(padding: const EdgeInsets.all(18), child: child),
  );

  Widget _recall(BuildContext context) => _glass(
    Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(question, style: type(18, weight: FontWeight.w600, height: 1.28)),
        const SizedBox(height: 14),
        Row(
          spacing: 8,
          children: [
            for (final (i, choice) in choices.indexed)
              Expanded(
                child: Semantics(
                  button: true,
                  child: GestureDetector(
                    onTap: picked >= 0
                        ? null
                        : () {
                            Haptics.commit();
                            pick(i);
                          },
                    child: AnimatedContainer(
                      duration: motion(context, 320),
                      height: 48,
                      alignment: Alignment.center,
                      decoration: BoxDecoration(
                        color: picked < 0
                            ? const Color(0x33ffffff)
                            : choice.flag('right')
                            ? const Color(0xff2f9e5b)
                            : picked == i
                            ? const Color(0xff8f3b38)
                            : const Color(0x1affffff),
                        borderRadius: BorderRadius.circular(18),
                      ),
                      child: Text(
                        choice.text('text'),
                        style: type(16, weight: FontWeight.w600),
                      ),
                    ),
                  ),
                ),
              ),
          ],
        ),
        AnimatedSize(
          duration: motion(context, 340),
          curve: curve,
          alignment: Alignment.topCenter,
          child: picked < 0
              ? const SizedBox(width: double.infinity)
              : Padding(
                  padding: const EdgeInsets.only(top: 12),
                  child: Text(reply, style: type(15.5, height: 1.4)),
                ),
        ),
      ],
    ),
  );

  Widget _playing(BuildContext context) => _glass(
    Column(
      children: [
        Row(
          spacing: 14,
          children: [
            GestureDetector(
              onTap: open,
              child: Jacket(cover, width: 46, radius: 7),
            ),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 3,
                children: [
                  Text(title, style: type(17, weight: FontWeight.w600)),
                  Text(left, style: type(14.5, color: const Color(0xccffffff))),
                ],
              ),
            ),
            SizedBox(
              width: 38,
              height: 30,
              child: Ambient(
                seconds: 3,
                builder: (context, turn, _) =>
                    CustomPaint(painter: _Voice(turn, playing)),
              ),
            ),
            Semantics(
              button: true,
              label: playing ? 'Pause' : 'Play',
              child: GestureDetector(
                onTap: () {
                  Haptics.press();
                  toggle(!playing);
                },
                child: SizedBox.square(
                  dimension: 46,
                  child: WpGlyph(
                    playing ? Icons.pause_rounded : Icons.play_arrow_rounded,
                    size: 34,
                    color: Colors.white,
                  ),
                ),
              ),
            ),
          ],
        ),
        const SizedBox(height: 14),
        ClipRRect(
          borderRadius: BorderRadius.circular(4),
          child: LinearProgressIndicator(
            value: progress.clamp(0, 1),
            minHeight: 6,
            color: Colors.white,
            backgroundColor: const Color(0x40ffffff),
          ),
        ),
      ],
    ),
  );
}

class _Voice extends CustomPainter {
  const _Voice(this.turn, this.on);
  final double turn;
  final bool on;
  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..strokeWidth = 3.4
      ..strokeCap = StrokeCap.round
      ..color = const Color(0xffff9f84);
    for (var i = 0; i < 6; i++) {
      final tall = on ? 5 + 9 * (.5 + .5 * wave(turn * 3, i * .19)) : 2.5;
      final x = 3 + i * (size.width - 6) / 5;
      canvas.drawLine(
        Offset(x, size.height / 2 - tall),
        Offset(x, size.height / 2 + tall),
        paint,
      );
    }
  }

  @override
  bool shouldRepaint(_Voice old) => old.turn != turn || old.on != on;
}
