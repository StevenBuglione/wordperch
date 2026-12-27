import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../kit.dart';
import '../ui/reader_segments.dart';
import '../ui/wp_glyph.dart';
import 'first_met.dart';
import 'i18n/language.dart';

class PhoneXrayPanel extends StatelessWidget {
  const PhoneXrayPanel({
    required this.title,
    required this.scope,
    required this.name,
    required this.back,
    this.previous,
    required this.change,
    required this.child,
    super.key,
  });

  final String title, scope;
  final String? name, previous;
  final VoidCallback back;
  final ValueChanged<String> change;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tone = Tones.of(context);
    final large =
        MediaQuery.textScalerOf(context).scale(17) > 22 ||
        MediaQuery.sizeOf(context).height < 640;
    final close = circle(
      w.clientCloseXRay,
      Icons.close,
      () => Navigator.pop(context),
    );
    return DraggableScrollableSheet(
      expand: false,
      snap: true,
      snapSizes: large ? null : const [.66],
      initialChildSize: large ? 1 : .66,
      minChildSize: large ? .72 : .44,
      builder: (context, scroll) => Material(
        color: tone.raised,
        borderRadius: const BorderRadius.vertical(top: Radius.circular(32)),
        clipBehavior: Clip.antiAlias,
        child: Column(
          children: [
            Container(
              margin: const EdgeInsets.only(top: 7, bottom: 4),
              width: 36,
              height: 5,
              decoration: pane(fill: tone.ink.withValues(alpha: .28)),
            ),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 14),
              child: Row(
                spacing: 8,
                children: [
                  if (name == null)
                    const SizedBox(width: 44)
                  else
                    circle(
                      previous == null ? w.readerXrayBack : w.commonBack,
                      Icons.arrow_back_ios_new,
                      back,
                    ),
                  Expanded(
                    child: Semantics(
                      header: true,
                      child: Column(
                        children: [
                          text(
                            name ?? 'X-Ray',
                            18,
                            bold: true,
                            lines: 1,
                            tracking: -.35,
                            phone: PhoneText.body,
                          ),
                          text(
                            previous == null
                                ? title
                                : '${w.clientConnections} · $previous',
                            14,
                            color: tone.secondary,
                            lines: 1,
                            phone: PhoneText.note,
                          ),
                        ],
                      ),
                    ),
                  ),
                  close,
                ],
              ),
            ),
            if (name == null)
              Padding(
                padding: const EdgeInsets.fromLTRB(
                  UiEdge.page,
                  6,
                  UiEdge.page,
                  0,
                ),
                child: ReaderSegments<String>(
                  values: {
                    'page': w.settingsPage,
                    'chapter': w.notesOrderChapter,
                    'book': w.readerLayoutBook,
                  },
                  selected: scope,
                  choose: change,
                ),
              ),
            Expanded(
              child: SingleChildScrollView(
                key: PageStorageKey((scope, name)),
                controller: scroll,
                padding: EdgeInsets.fromLTRB(
                  UiEdge.page,
                  16,
                  UiEdge.page,
                  24 + MediaQuery.paddingOf(context).bottom,
                ),
                child: TweenAnimationBuilder<double>(
                  tween: Tween(begin: 0, end: 1),
                  duration: motion(context, 225),
                  curve: Curves.easeOut,
                  builder: (_, t, body) => Transform.translate(
                    offset: Offset(0, (1 - t) * 8),
                    child: Opacity(opacity: t, child: body),
                  ),
                  child: child,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class PhoneXrayIndex extends StatelessWidget {
  const PhoneXrayIndex(this.entries, this.scope, this.select, {super.key});
  final List<Json> entries;
  final String scope;
  final ValueChanged<String> select;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tone = Tones.of(context);
    final groups = <String, List<Json>>{};
    for (final entry in entries) {
      final key = switch (entry['kind']) {
        'person' => w.libraryPeople,
        'place' => w.readerXrayPlaces,
        _ => 'X-Ray',
      };
      (groups[key] ??= []).add(entry);
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final group in groups.entries) ...[
          Semantics(
            header: true,
            child: text(
              group.key,
              19,
              bold: true,
              tracking: -.35,
              phone: PhoneText.lead,
            ),
          ),
          gap(4),
          for (final (i, entry) in group.value.indexed) ...[
            if (i > 0)
              Divider(height: 1, color: tone.ink.withValues(alpha: .12)),
            _entry(context, entry),
          ],
          gap(16),
        ],
      ],
    );
  }

  Widget _entry(BuildContext context, Json entry) {
    final w = context.words;
    final tone = Tones.of(context);
    final name = entry['name'] as String;
    final count = entry['mentions'] as int?;
    final total = entry['total'] as int;
    final caption = scope == 'book' || count == null
        ? metInBook(w, total, entry['firstChapter'])
        : [
            scope == 'page'
                ? w.readerXrayLinePage(count, count)
                : w.readerXrayLineChapter(count, count),
            if (total != count) w.readerXrayLineSoFar(total, total),
          ].join(' · ');
    return Press(
      '$name, $caption',
      () => select(name),
      Padding(
        padding: const EdgeInsets.symmetric(vertical: 11),
        child: Row(
          spacing: 10,
          children: [
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text(name, 17, weight: FontWeight.w500, tracking: -.25),
                  gap(2),
                  text(
                    caption,
                    14,
                    color: tone.secondary,
                    phone: PhoneText.second,
                  ),
                ],
              ),
            ),
            WpGlyph(Icons.chevron_right, size: 17, color: tone.secondary),
          ],
        ),
      ),
      grow: false,
    );
  }
}
