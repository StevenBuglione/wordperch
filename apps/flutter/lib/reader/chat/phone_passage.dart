import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';

enum PassageChoice { note, talk }

Future<PassageChoice?> showPhonePassage(
  BuildContext context, {
  required String label,
  required String quote,
  bool selected = false,
  bool canAnnotate = false,
  Future<VoidCallback?>? talk,
}) {
  FocusManager.instance.primaryFocus?.unfocus();
  final tone = Tones.of(context);
  Widget content(BuildContext c, void Function(PassageChoice?) finish) {
    final w = c.words;
    final title = selected ? w.aiSelectedPassage : w.tvReaderCited;
    return SafeArea(
      top: false,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Container(
            width: 36,
            height: 5,
            margin: const EdgeInsets.only(top: 7, bottom: 4),
            decoration: pane(fill: tone.ink.withValues(alpha: .28)),
          ),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 14),
            child: Row(
              children: [
                const SizedBox(width: 44),
                Expanded(
                  child: Semantics(
                    header: true,
                    child: text(
                      title,
                      18,
                      bold: true,
                      tracking: -.3,
                      lines: 2,
                      align: TextAlign.center,
                      phone: PhoneText.body,
                    ),
                  ),
                ),
                circle(w.commonClose, Icons.close, () => finish(null)),
              ],
            ),
          ),
          Flexible(
            child: SingleChildScrollView(
              padding: const EdgeInsets.fromLTRB(
                UiEdge.page,
                24,
                UiEdge.page,
                26,
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  text(
                    quote,
                    23,
                    book: true,
                    height: 1.36,
                    phone: PhoneText.lead,
                  ),
                  gap(20),
                  Row(
                    children: [
                      WpGlyph(
                        Icons.menu_book_outlined,
                        size: 18,
                        color: tone.secondary,
                      ),
                      gap(9),
                      Expanded(child: text(label, 15, color: tone.secondary)),
                    ],
                  ),
                ],
              ),
            ),
          ),
          if (canAnnotate)
            Padding(
              padding: const EdgeInsets.fromLTRB(
                UiEdge.page,
                0,
                UiEdge.page,
                20,
              ),
              child: FutureBuilder<VoidCallback?>(
                future: talk,
                builder: (context, available) {
                  final note = action(
                    w.clientAddNote,
                    Icons.edit_square,
                    () => finish(PassageChoice.note),
                    primary: true,
                  );
                  if (!available.hasData) {
                    return SizedBox(width: double.infinity, child: note);
                  }
                  final speak = action(
                    w.readerTalkPassage,
                    Icons.graphic_eq,
                    () => finish(PassageChoice.talk),
                    caption: w.readerTalk,
                  );
                  if (MediaQuery.textScalerOf(context).scale(17) > 21) {
                    return Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      spacing: 10,
                      children: [note, speak],
                    );
                  }
                  return Row(
                    spacing: 12,
                    children: [
                      Expanded(child: note),
                      Expanded(child: speak),
                    ],
                  );
                },
              ),
            ),
        ],
      ),
    );
  }

  return showReaderSheet<PassageChoice>(
    context: context,
    barrierColor: const Color(0x62000000),
    backgroundColor: tone.raised,
    rounded: true,
    builder: (c) => content(c, (choice) => Navigator.pop(c, choice)),
  );
}

class PhoneAttribution extends StatelessWidget {
  const PhoneAttribution(this.label, this.quote, {super.key});
  final String label;
  final String? quote;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final linked = quote != null && quote!.trim().isNotEmpty;
    final calm = displayOf(context).mobile;
    final color = linked && !calm
        ? GlassSurface.selection(context)
        : tone.secondary;
    final line = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        WpGlyph(Icons.menu_book_outlined, size: calm ? 18 : 17, color: color),
        gap(7),
        Flexible(
          child: text(
            label,
            calm ? 17 : 13,
            lines: 2,
            weight: calm ? null : FontWeight.w500,
            color: calm && linked ? tone.ink : color,
          ),
        ),
        if (linked) ...[
          gap(2),
          WpGlyph(Icons.chevron_right, size: 15, color: color),
        ],
      ],
    );
    if (!linked) return line;
    return Press(
      '${context.words.tvReaderCited}, $label',
      () async {
        await showPhonePassage(context, label: label, quote: quote!);
      },
      ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 44),
        child: line,
      ),
      grow: false,
    );
  }
}
