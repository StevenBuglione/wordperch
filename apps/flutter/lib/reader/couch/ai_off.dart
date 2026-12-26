import 'package:material_ui/material_ui.dart';

import '../../domain/lent_ai.dart';
import '../../kit.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'panes.dart';
import 'rows.dart';

extension AiOnThisTv on LibrarySession {
  LentAi get lentAi => tv?.ai.value ?? LentAi.everything;
}

class CouchAiOff extends StatelessWidget {
  const CouchAiOff({this.byUse = false, this.focusNode, super.key});
  final bool byUse;
  final FocusNode? focusNode;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    return ReadStep(
      Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 8,
        children: [
          text(words.tvAiOff, CouchText.body, bold: true, height: 1.4),
          text(
            byUse ? words.tvByUseOffHow : words.tvAiOffHow,
            CouchText.small,
            color: muted,
            height: 1.4,
          ),
        ],
      ),
      focusNode: focusNode,
    );
  }
}
