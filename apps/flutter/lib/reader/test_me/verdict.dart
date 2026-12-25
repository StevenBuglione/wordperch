import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import 'plan.dart';

TextStyle whereStyle(BuildContext context, LineSizes sizes) => type(
  sizes == LineSizes.couch ? 26 : 15,
  weight: FontWeight.w500,
  color: Tones.of(context).ink.withValues(alpha: .74),
  tracking: -.2,
);

class Verdict extends StatelessWidget {
  const Verdict(
    this.words, {
    required this.title,
    required this.note,
    this.also = '',
    super.key,
  });
  final String words, also;
  final TextStyle title, note;

  @override
  Widget build(BuildContext context) => Semantics(
    liveRegion: true,
    container: true,
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(words, textScaler: LinePlan.headingScale(context), style: title),
        if (also.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(top: 6),
            child: Text(
              also,
              style: note.copyWith(color: note.color!.withValues(alpha: .78)),
            ),
          ),
      ],
    ),
  );
}
