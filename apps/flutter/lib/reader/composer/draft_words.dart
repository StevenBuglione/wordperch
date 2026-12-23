import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../i18n/language.dart';

class DraftWords extends StatelessWidget {
  const DraftWords(
    this.words, {
    required this.size,
    this.lines = 1,
    this.book = false,
    this.height = 1.28,
    super.key,
  });
  final String words;
  final double size, height;
  final int lines;
  final bool book;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Text.rich(
      TextSpan(
        children: [
          TextSpan(
            text: context.words.aiChatsDraft,
            style: type(
              size - (book ? 1 : 0),
              weight: FontWeight.w600,
              color: tone.accent,
              height: height,
            ),
          ),
          const TextSpan(text: '  '),
          TextSpan(text: words),
        ],
        style: type(
          size,
          book: book,
          color: book ? tone.secondary : tone.coverCaption,
          height: height,
        ),
      ),
      maxLines: lines,
      overflow: TextOverflow.ellipsis,
    );
  }
}
