import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../chat/phone_passage.dart';
import '../i18n/language.dart';
import 'desk.dart';

class AnswerSources extends StatefulWidget {
  const AnswerSources(this.desk, this.cites, {super.key});
  final ChatDesk desk;
  final List<Json> cites;

  @override
  State<AnswerSources> createState() => _AnswerSourcesState();
}

class _AnswerSourcesState extends State<AnswerSources> {
  static const few = 3;
  bool all = false;

  Widget _source(Json cite) => cite['origin'] == 'chat'
      ? ChatSource(cite['label'] as String? ?? '', switch (cite['thread']) {
          final String thread => () => unawaited(widget.desk.open(thread)),
          _ => null,
        })
      : PhoneAttribution(
          (cite['label'] as String).replaceAll(' · ', ', '),
          cite['quote'] as String?,
        );

  @override
  Widget build(BuildContext context) {
    final cites = widget.cites;
    final folds = cites.length > few + 1;
    final words = all
        ? context.words.composerSourcesFewer
        : context.words.composerSourcesMore(cites.length - few);
    return Wrap(
      spacing: 18,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        for (final cite in folds && !all ? cites.take(few) : cites)
          _source(cite),
        if (folds)
          Semantics(
            expanded: all,
            child: Press(
              words,
              () => setState(() => all = !all),
              ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 44, minWidth: 44),
                child: Align(
                  alignment: AlignmentDirectional.centerStart,
                  widthFactor: 1,
                  heightFactor: 1,
                  child: text(
                    words,
                    16,
                    color: Tones.of(context).secondary,
                    phone: PhoneText.second,
                  ),
                ),
              ),
              grow: false,
              radius: 8,
            ),
          ),
      ],
    );
  }
}

class ChatSource extends StatelessWidget {
  const ChatSource(this.title, this.open, {super.key});
  final String title;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final color = tone.secondary;
    double grown(double size) =>
        MediaQuery.textScalerOf(context).scale(size).clamp(size, size * 1.6);
    final line = ConstrainedBox(
      constraints: BoxConstraints(minHeight: open == null ? 32 : 44),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          WpGlyph(Icons.chat_bubble_outline, size: grown(18), color: color),
          gap(7),
          Flexible(
            child: text(
              title,
              16,
              color: open == null ? color : tone.ink,
              lines: 2,
              phone: PhoneText.body,
            ),
          ),
          if (open != null) ...[
            gap(2),
            WpGlyph(Icons.chevron_right, size: grown(14), color: color),
          ],
        ],
      ),
    );
    final go = open;
    return go == null ? line : Press(title, go, line, grow: false, radius: 8);
  }
}
