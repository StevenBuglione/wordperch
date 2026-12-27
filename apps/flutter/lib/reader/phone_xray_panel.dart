import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../kit.dart';
import '../ui/reader_segments.dart';
import '../ui/wp_glyph.dart';
import 'contents/panel.dart';
import 'first_met.dart';
import 'i18n/language.dart';
import 'reading_session.dart';
import 'themes/controls.dart';

class PhoneXrayPanel extends StatelessWidget {
  const PhoneXrayPanel(
    this.r, {
    required this.title,
    required this.scope,
    required this.name,
    required this.back,
    this.previous,
    required this.change,
    required this.child,
    super.key,
  });

  final ReadingSession r;
  final String title, scope;
  final String? name, previous;
  final VoidCallback back;
  final ValueChanged<String> change;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final window = MediaQuery.sizeOf(context).height;
    final large =
        MediaQuery.textScalerOf(context).scale(17) > 22 || window < 640;
    return TweenAnimationBuilder<double>(
      tween: Tween(end: large || name != null ? .84 : .66),
      duration: motion(context, 320),
      curve: Curves.easeOutCubic,
      builder: (context, share, inside) =>
          ReadingPanel(r, height: window * share, child: inside!),
      child: Builder(
        builder: (context) => Column(
          children: [
            _heading(context),
            if (name == null) _scopes(context),
            Expanded(
              child: SingleChildScrollView(
                key: PageStorageKey((scope, name)),
                primary: false,
                padding: const EdgeInsets.fromLTRB(24, 10, 24, 28),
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

  Widget _heading(BuildContext context) {
    final w = context.words;
    return Padding(
      padding: EdgeInsets.fromLTRB(name == null ? 24 : 14, 14, 14, 10),
      child: Row(
        spacing: 10,
        children: [
          if (name != null)
            RoundTool(
              previous == null ? w.readerXrayBack : w.commonBack,
              Icons.chevron_left,
              back,
            ),
          Expanded(
            child: Semantics(
              header: true,
              child: MediaQuery.withClampedTextScaling(
                maxScaleFactor: 1.35,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text(
                      name ?? 'X-Ray',
                      20,
                      bold: true,
                      tracking: -.45,
                      lines: 1,
                    ),
                    text(
                      previous == null
                          ? title
                          : '${w.clientConnections} · $previous',
                      PhoneText.second.size,
                      color: Tones.of(context).secondary,
                      lines: 1,
                    ),
                  ],
                ),
              ),
            ),
          ),
          RoundTool(
            w.clientCloseXRay,
            Icons.close_rounded,
            () => Navigator.pop(context),
          ),
        ],
      ),
    );
  }

  Widget _scopes(BuildContext context) {
    final w = context.words, light = Tones.of(context) == Tones.paper;
    return Padding(
      padding: const EdgeInsets.fromLTRB(18, 0, 18, 8),
      child: ReaderSegments<String>(
        values: {
          'page': w.settingsPage,
          'chapter': w.notesOrderChapter,
          'book': w.readerLayoutBook,
        },
        selected: scope,
        rail: light ? const Color(0x12000000) : null,
        thumb: light ? Colors.white : null,
        choose: change,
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
