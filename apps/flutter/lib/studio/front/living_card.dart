import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import 'books.dart';
import 'jackets.dart';
import 'pieces.dart';

enum CatchUpMoment { away, fresh, arriving, plain }

class LivingCard extends StatelessWidget {
  const LivingCard(this.moment, {super.key});
  final CatchUpMoment moment;

  (String, String) get _words => switch (moment) {
    CatchUpMoment.away => (
      'Since Saturday',
      'Mara has the key, and Tomas knows it. She left him at the ferry steps '
          'an hour before the tide.',
    ),
    CatchUpMoment.fresh => (
      'From this afternoon',
      'Who else could have moved the lantern on the gate?',
    ),
    CatchUpMoment.arriving => (
      'Since Saturday',
      'You stopped as Mara reached the ferry steps.',
    ),
    CatchUpMoment.plain => (
      'Where you stopped',
      '“She counted the posts as her mother had taught her, one for each '
          'hour.”',
    ),
  };

  @override
  Widget build(BuildContext context) {
    final (since, words) = _words;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: pageEdge),
      child: Panel(
        name: '$since. $words',
        fill: JacketScope.tint(context, riverGate),
        padding: const EdgeInsets.fromLTRB(20, 16, 20, 15),
        child: SizedBox(
          width: double.infinity,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              text(
                since,
                13,
                color: quietOnTint(context),
                weight: FontWeight.w500,
              ),
              gap(5),
              text(words, 20, book: true, height: 1.25, tracking: -.15),
              gap(10),
              const _SinceLine(),
            ],
          ),
        ),
      ),
    );
  }
}

class _SinceLine extends StatelessWidget {
  const _SinceLine();

  @override
  Widget build(BuildContext context) => SizedBox(
    height: 30,
    child: Row(
      spacing: 16,
      children: [
        Expanded(
          child: CustomPaint(
            painter: _Moments(Tones.of(context).ink, readingGold(context)),
            child: const SizedBox.expand(),
          ),
        ),
        const _Faces(['M', 'T']),
      ],
    ),
  );
}

class _Moments extends CustomPainter {
  const _Moments(this.ink, this.place);
  final Color ink, place;

  @override
  void paint(Canvas canvas, Size size) {
    final y = size.height / 2;
    final line = Paint()
      ..color = ink.withValues(alpha: .28)
      ..strokeWidth = 2
      ..strokeCap = StrokeCap.round;
    canvas.drawLine(Offset(1, y), Offset(size.width - 5, y), line);
    for (final at in const [.08, .3, .46, .72]) {
      canvas.drawCircle(
        Offset(size.width * at, y),
        3.5,
        Paint()..color = ink.withValues(alpha: .82),
      );
    }
    canvas.drawCircle(Offset(size.width - 5, y), 5, Paint()..color = place);
  }

  @override
  bool shouldRepaint(_Moments old) => old.ink != ink || old.place != place;
}

class _Faces extends StatelessWidget {
  const _Faces(this.names);
  final List<String> names;

  @override
  Widget build(BuildContext context) => MediaQuery.withNoTextScaling(
    child: Row(
      spacing: 6,
      children: [
        for (final name in names)
          Container(
            width: 30,
            height: 30,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: Tones.of(context).ink.withValues(alpha: .14),
            ),
            child: text(
              name,
              15,
              book: true,
              weight: FontWeight.w500,
              height: 1,
            ),
          ),
      ],
    ),
  );
}
