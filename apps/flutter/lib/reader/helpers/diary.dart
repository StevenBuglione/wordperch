import 'package:material_ui/material_ui.dart';

import '../../data/helpers.dart';
import '../../kit.dart';
import '../front/parts.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../settings/phone_rows.dart';
import 'parts.dart';

class DiaryPaper extends StatelessWidget {
  const DiaryPaper(this.session, this.entries, {this.open, super.key});
  final LibrarySession session;
  final List<HelperDiaryEntry> entries;
  final ValueChanged<HelperBook>? open;

  @override
  Widget build(BuildContext context) => PhoneGroup([
    for (final entry in entries)
      if (open case final open?)
        Press(
          [helperBookName(context, entry.book), ...entry.lines].join(', '),
          () => open(entry.book),
          _Entry(session, entry),
          radius: UiCorner.group,
          grow: false,
        )
      else
        MergeSemantics(child: _Entry(session, entry)),
  ], after: 0);
}

class _Entry extends StatelessWidget {
  const _Entry(this.session, this.entry);
  final LibrarySession session;
  final HelperDiaryEntry entry;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 16),
    child: Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 16,
      children: [
        ExcludeSemantics(
          child: SeatedCover(session, coverOf(entry.book), 66, widest: 48),
        ),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              text(
                entry.book.title,
                PhoneText.body.size,
                weight: FontWeight.w600,
                tracking: -.4,
                height: 1.2,
              ),
              if (entry.book.day case final day?) ...[
                gap(2),
                text(day, PhoneText.second.size, color: quiet(context)),
              ],
              for (final line in entry.lines) ...[
                gap(8),
                text(
                  context.words.quoted(line),
                  PhoneText.body.size,
                  book: true,
                  optical: true,
                  tracking: -.2,
                  height: 1.35,
                  lines: largeText(context) ? null : 6,
                ),
              ],
            ],
          ),
        ),
      ],
    ),
  );
}

class DiaryEmpty extends StatelessWidget {
  const DiaryEmpty({super.key});

  @override
  Widget build(BuildContext context) => text(
    context.words.helpersDiaryEmpty,
    PhoneText.body.size,
    height: 1.35,
    color: quietOnTint(context),
  );
}
