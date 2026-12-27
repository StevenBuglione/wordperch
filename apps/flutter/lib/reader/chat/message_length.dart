import 'package:material_ui/material_ui.dart';

import '../../domain/ai_problems.dart';
import '../../domain/model_usage.dart';
import '../../kit.dart';
import '../i18n/language.dart';

bool nearLongest(String draft) => draft.trim().length >= longestMessage * .9;

bool pastLongest(String draft) => draft.trim().length > longestMessage;

class MessageLength extends StatelessWidget {
  const MessageLength(this.draft, {required this.size, super.key});
  final String draft;
  final double size;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final long = pastLongest(draft);
    final length = groupedCount(draft.trim().length);
    final most = groupedCount(longestMessage);
    return Semantics(
      liveRegion: long,
      child: text(
        long
            ? context.words.aiMessageTooLong(length, most)
            : context.words.aiMessageLength(length, most),
        size,
        color: long ? tones.danger : tones.secondary,
        lines: 1,
      ),
    );
  }
}
