import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'panes.dart';
import 'rows.dart';

extension AiOnThisTv on LibrarySession {
  bool get lendsAi => tv?.ai.value ?? true;
}

class CouchAiOff extends StatelessWidget {
  const CouchAiOff({this.focusNode, super.key});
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
          text(words.tvAiOffHow, CouchText.small, color: muted, height: 1.4),
        ],
      ),
      focusNode: focusNode,
    );
  }
}
