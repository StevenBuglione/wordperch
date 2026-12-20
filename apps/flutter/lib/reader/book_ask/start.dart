import 'package:flutter/material.dart';

import '../../data/catalog.dart';
import '../../domain/study_shortcuts.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../study/book_intro.dart';

class BookAskStart extends StatelessWidget {
  const BookAskStart(this.session, this.book, this.ask, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final ValueChanged<String> ask;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final w = context.words;
    final tv = d.couch, short = d.short;
    final choices = [
      (
        Icons.people_outline,
        w.studyExploreCharacters,
        'Who are the characters so far?',
      ),
      (Icons.history, w.studyExploreTimeline, 'Chapter by chapter'),
      (Icons.menu_book, w.studyExploreGlossary, 'Make me a glossary'),
      (
        Icons.graphic_eq,
        w.studyExploreMentions,
        'Chart the most mentioned people',
      ),
      (Icons.quiz_outlined, w.studyQuizMe, 'Quiz me'),
      (Icons.edit_note, w.studyExploreMyNotes, 'My notes'),
    ];
    if (d.touchTools) {
      final intro = StudyBookIntro(
        session,
        book,
        caption: w.studyAskWithinPages,
        action: Wrap(
          spacing: 10,
          runSpacing: 10,
          alignment: WrapAlignment.center,
          children: [
            action(
              w.studyCatchMeUp,
              Icons.history,
              () => ask(CatchUpAsk.recap.prompt),
              primary: true,
              size: 48,
            ),
            action(
              w.studyQuizMe,
              Icons.quiz_outlined,
              () => ask('Quiz me'),
              size: 48,
            ),
          ],
        ),
      );
      final links = Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final (i, (icon, label, prompt))
              in choices.where((v) => v.$3 != 'Quiz me').indexed) ...[
            if (i > 0)
              Divider(height: 1, indent: 44, color: Tones.of(context).control),
            Press(
              label,
              () => ask(prompt),
              ConstrainedBox(
                constraints: BoxConstraints(
                  minHeight: short
                      ? 44
                      : d.portraitTablet
                      ? 62
                      : 53,
                ),
                child: Row(
                  spacing: 16,
                  children: [
                    WpGlyph(icon, size: 24),
                    Expanded(child: text(label, 18)),
                    const WpGlyph(Icons.chevron_right, color: muted, size: 19),
                  ],
                ),
              ),
              radius: 12,
              grow: false,
            ),
          ],
        ],
      );
      final heading = Semantics(
        header: true,
        child: text(w.studyExploreThisBook, 22, bold: true, tracking: -.6),
      );
      if (d.landscapeTablet) {
        return Center(
          child: ConstrainedBox(
            constraints: BoxConstraints(
              maxWidth: 924,
              minHeight: (d.h * .62).clamp(400, 640),
            ),
            child: Row(
              children: [
                Expanded(child: intro),
                gap(58),
                Expanded(
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [heading, gap(16), links],
                  ),
                ),
              ],
            ),
          ),
        );
      }
      if (short) {
        return Row(
          children: [
            Expanded(child: intro),
            gap(28),
            Expanded(child: links),
          ],
        );
      }
      return Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 620),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              intro,
              gap(d.portraitTablet ? 32 : 16),
              heading,
              gap(8),
              links,
            ],
          ),
        ),
      );
    }
    return LayoutBuilder(
      builder: (context, box) {
        final wide = box.maxWidth >= 520;
        final columns = short && box.maxWidth >= 640
            ? 3
            : wide
            ? 2
            : 1;
        final space = short
            ? 6.0
            : tv
            ? 22.0
            : 10.0;
        final coverWidth = short
            ? 40.0
            : tv
            ? 148.0
            : wide
            ? 116.0
            : 74.0;
        final tone = Tones.of(context);
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: space,
          children: [
            Container(
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(24),
                gradient: LinearGradient(
                  colors: [
                    tone.resolve(muted).withValues(alpha: .13),
                    tone.raised,
                  ],
                ),
              ),
              padding: EdgeInsets.all(
                short
                    ? 8
                    : tv
                    ? 36
                    : wide
                    ? 28
                    : 16,
              ),
              child: Row(
                spacing: wide && !short ? 28 : 16,
                children: [
                  BookCover(session, book, coverWidth * 1.5),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      spacing: space,
                      children: [
                        Semantics(
                          header: true,
                          child: text(
                            book.title,
                            short
                                ? 21
                                : tv
                                ? 52
                                : wide
                                ? 37
                                : 23,
                            book: true,
                            lines: short ? 1 : 3,
                          ),
                        ),
                        text(
                          w.studyAskWithinPages,
                          tv
                              ? 25
                              : wide && !short
                              ? 17
                              : 14,
                          height: 1.35,
                          color: muted,
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
            action(
              w.studyCatchMeUp,
              Icons.auto_awesome_outlined,
              () => ask(CatchUpAsk.recap.prompt),
              tv: tv,
              primary: true,
            ),
            if (!short)
              Semantics(
                header: true,
                child: text(w.studyExploreThisBook, tv ? 32 : 20, bold: true),
              ),
            Wrap(
              spacing: space,
              runSpacing: space,
              children: [
                for (final (i, (icon, label, prompt)) in choices.indexed)
                  SizedBox(
                    width: (box.maxWidth - (columns - 1) * space) / columns,
                    child: Material(
                      color: tone.raised,
                      borderRadius: BorderRadius.circular(tv ? 24 : 16),
                      clipBehavior: Clip.antiAlias,
                      child: InkWell(
                        autofocus: tv && i == 0,
                        onTap: () => ask(prompt),
                        child: Padding(
                          padding: EdgeInsets.symmetric(
                            horizontal: tv ? 26 : 16,
                            vertical: short
                                ? 10
                                : tv
                                ? 24
                                : 16,
                          ),
                          child: Row(
                            spacing: 12,
                            children: [
                              WpGlyph(icon, size: tv ? 32 : 21),
                              Expanded(
                                child: text(label, tv ? 25 : 16, bold: true),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ],
        );
      },
    );
  }
}
