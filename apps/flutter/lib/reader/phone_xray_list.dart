import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../kit.dart';
import 'first_met.dart';
import 'i18n/language.dart';

class PhoneXrayList extends StatelessWidget {
  const PhoneXrayList(this.entries, this.scope, this.select, {super.key});
  final List<Json> entries;
  final String scope;
  final ValueChanged<String> select;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (c, b) {
      final columns =
          MediaQuery.textScalerOf(c).scale(1) <= 1.2 && b.maxWidth >= 660
          ? 3
          : 1;
      return Wrap(
        spacing: 8,
        runSpacing: 8,
        children: [
          for (final e in entries)
            SizedBox(
              width: (b.maxWidth - (columns - 1) * 8) / columns,
              child: entry(c, e),
            ),
        ],
      );
    },
  );

  Widget entry(BuildContext context, Json e) {
    final w = context.words;
    final title = e['name'] as String;
    final kind = e['kind'] == 'person' ? w.tvReaderPerson : w.tvReaderPlace;
    final count = (scope == 'book' ? e['total'] : e['mentions']) as int;
    final info = switch (scope) {
      'book' => metInBook(w, count, e['firstChapter']),
      'page' => w.readerXrayLinePage(count, count),
      _ => w.readerXrayMentions(count, count),
    };
    final caption = '$kind · $info';
    return Press(
      '$title, $caption',
      () => select(title),
      Container(
        constraints: const BoxConstraints(minHeight: 64),
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(UiCorner.cell),
          color: Tones.of(context).ink.withValues(alpha: .078),
        ),
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            text(title, 16, bold: true, lines: 2, phone: PhoneText.body),
            gap(3),
            text(
              caption,
              14,
              color: Tones.of(context).secondary,
              phone: PhoneText.second,
            ),
          ],
        ),
      ),
      radius: UiCorner.cell,
      grow: false,
    );
  }
}

class PhoneXrayPage extends StatelessWidget {
  const PhoneXrayPage({
    required this.label,
    required this.back,
    required this.scope,
    required this.child,
    super.key,
  });
  final String label, scope;
  final VoidCallback? back;
  final Widget child;
  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (back != null)
          Row(
            children: [
              circle(
                context.words.readerXrayBack,
                Icons.arrow_back_ios_new,
                back!,
                flat: true,
              ),
              Expanded(child: text(label, 20, bold: true, lines: 1)),
            ],
          )
        else
          ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 44),
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: Wrap(
                spacing: 7,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: [
                  text(
                    context.words.settingsXray,
                    21,
                    bold: true,
                    phone: PhoneText.lead,
                  ),
                  text(label, 13, color: muted),
                ],
              ),
            ),
          ),
        Expanded(
          child: AnimatedSwitcher(
            duration: motion(context, 230),
            switchInCurve: const Interval(.42, 1, curve: Curves.easeOutCubic),
            switchOutCurve: const Interval(.6, 1, curve: Curves.easeInCubic),
            layoutBuilder: (current, previous) => Stack(
              fit: StackFit.expand,
              children: [
                for (final old in previous)
                  ExcludeSemantics(child: IgnorePointer(child: old)),
                ?current,
              ],
            ),
            child: SingleChildScrollView(
              key: PageStorageKey((scope, label, back != null)),
              padding: EdgeInsets.only(
                top: 4,
                bottom: MediaQuery.paddingOf(context).bottom + 10,
              ),
              child: child,
            ),
          ),
        ),
      ],
    );
  }
}
