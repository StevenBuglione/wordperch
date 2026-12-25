import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import 'questions.dart';

class ReadingAgain extends StatelessWidget {
  const ReadingAgain(this.round, {super.key});
  final TestRound round;

  static Color ground(BuildContext context) => Tones.of(context) == Tones.paper
      ? Tones.paper.canvas
      : const Color(0xff171614);

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final paper = tones == Tones.paper;
    final style = type(
      20,
      book: true,
      color: paper ? const Color(0xff1d1b18) : const Color(0xffe8e2d6),
      height: 1.5,
      optical: true,
    );
    return Padding(
      padding: const EdgeInsets.fromLTRB(28, 118, 28, 0),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(round.resume.$1, style: style, maxLines: 9),
          const SizedBox(height: 10),
          Stack(
            clipBehavior: Clip.none,
            children: [
              Positioned(
                left: -14,
                top: 5,
                child: Container(width: 3, height: 22, color: gold),
              ),
              Text(round.resume.$2, style: style),
            ],
          ),
        ],
      ),
    );
  }
}
