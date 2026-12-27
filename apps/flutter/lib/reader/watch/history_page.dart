import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/top_row.dart';
import '../chats/words.dart' show chatDay;
import '../collection_chrome.dart';
import '../components.dart';
import '../front/parts.dart';
import '../front/pushed_page.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../note_history.dart' show confirmNote;
import '../page_top.dart';
import '../phone_chrome.dart';
import '../shelves.dart';
import 'film_history.dart';
import 'open.dart';
import 'phone_cards.dart';
import 'words.dart';

Future<void> showFilmHistory(
  BuildContext context,
  LibrarySession session,
  BookAction book,
) => showPage<void>(
  context,
  CollectionDock.browse(context, FilmHistoryPage(session, book)),
  location: const ReaderLocation(['films', 'history'], 'Watch History'),
);

class FilmHistoryPage extends StatefulWidget {
  const FilmHistoryPage(this.session, this.book, {super.key});
  final LibrarySession session;
  final BookAction book;

  @override
  State<FilmHistoryPage> createState() => _FilmHistoryPageState();
}

class _FilmHistoryPageState extends State<FilmHistoryPage> {
  late final _history = FilmHistory(widget.session.films);

  static const _most = 720.0;

  @override
  void dispose() {
    _history.dispose();
    super.dispose();
  }

  Future<void> _clear() async {
    final words = context.words;
    final sure = await confirmNote(
      context,
      words.watchHistoryAsk,
      words.watchHistoryKeeps,
      words.watchHistoryClearNow,
      destructive: true,
    );
    if (!sure || !mounted) return;
    try {
      await _history.forget();
    } on Object catch (error) {
      if (mounted) toast(context, humanError(error));
    }
  }

  @override
  Widget build(BuildContext context) => PushedPage(
    ListenableBuilder(
      listenable: _history,
      builder: (context, _) => ReachTop(
        heading: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16),
          child: TopRow(
            context.words.watchHistory,
            leading: GlassSurface(
              child: circle(
                context.words.commonBack,
                Icons.arrow_back_ios_new,
                () => Navigator.pop(context),
                flat: true,
              ),
            ),
            trailing: _history.days.isEmpty
                ? null
                : GlassSurface(
                    child: circle(
                      context.words.watchHistoryClear,
                      Icons.delete_outline,
                      () => unawaited(_clear()),
                      flat: true,
                    ),
                  ),
          ),
        ),
        _content,
      ),
    ),
    most: _most,
  );

  Widget _content(BuildContext context, double status) {
    final days = _history.days, problem = _history.problem;
    if (days.isEmpty) {
      return Padding(
        padding: EdgeInsets.fromLTRB(UiEdge.page, status + 24, UiEdge.page, 0),
        child: Align(
          alignment: Alignment.topCenter,
          child: problem != null
              ? Notice(humanError(problem), retry: _history.retry)
              : _history.waiting
              ? const CircularProgressIndicator.adaptive()
              : text(
                  context.words.watchHistoryEmpty,
                  PhoneText.body.size,
                  align: TextAlign.center,
                  color: quiet(context),
                ),
        ),
      );
    }
    final now = DateTime.now();
    return ListView.builder(
      clipBehavior: Clip.none,
      padding: EdgeInsets.fromLTRB(
        UiEdge.page,
        status + 10,
        UiEdge.page,
        PhoneChrome.clearanceOf(context) + 24,
      ),
      itemCount: days.length,
      itemBuilder: (context, i) {
        if (i == days.length - 1) {
          WidgetsBinding.instance.addPostFrameCallback(
            (_) => unawaited(_history.more()),
          );
        }
        final (day, films) = days[i];
        return Align(
          alignment: Alignment.topCenter,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: _most),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Padding(
                  padding: EdgeInsets.only(top: i == 0 ? 0 : 26, bottom: 6),
                  child: Semantics(
                    container: true,
                    header: true,
                    child: text(
                      chatDay(context, day, now),
                      PhoneText.heading.size,
                      weight: FontWeight.w700,
                      tracking: -.55,
                      height: 1.18,
                    ),
                  ),
                ),
                for (final one in films) _line(context, one),
              ],
            ),
          ),
        );
      },
    );
  }

  static const _picture = 128.0;

  Widget _line(BuildContext context, SeenCard one) {
    final words = context.words, session = widget.session, card = one.card;
    final within = card.within, large = largeText(context);
    final picture = SizedBox(
      width: _picture,
      height: _picture * 9 / 16,
      child: ClipRRect(
        borderRadius: BorderRadius.circular(UiCorner.small),
        child: filmFace(session.films, card, _picture),
      ),
    );
    final said = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 2,
      children: [
        text(
          filmName(words, card),
          PhoneText.body.size,
          weight: FontWeight.w600,
          lines: large ? null : 2,
        ),
        if (within != null)
          text(
            [?within.long(words), card.title].join(' · '),
            PhoneText.second.size,
            color: quiet(context),
            lines: large ? null : 2,
          ),
        if (card.note(words) case final note?)
          text(
            note,
            PhoneText.second.size,
            color: quiet(context),
            lines: large ? null : 1,
          ),
      ],
    );
    return Builder(
      builder: (cell) => Press(
        filmSpoken(words, card),
        () => unawaited(openFilm(context, session, card, widget.book)),
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 8),
          child: large
              ? Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 10,
                  children: [picture, said],
                )
              : Row(
                  spacing: 14,
                  children: [
                    picture,
                    Expanded(child: said),
                  ],
                ),
        ),
        radius: UiCorner.small,
        grow: false,
        onLongPress: () {
          Haptics.open();
          unawaited(showFilmMenu(cell, session, card, widget.book));
        },
      ),
    );
  }
}
