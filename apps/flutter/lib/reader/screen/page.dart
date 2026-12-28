import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/book_films.dart';
import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/leave_page.dart';
import '../adding/details.dart' show DetailAction, DetailGroup;
import '../admin/administering.dart';
import '../admin/common.dart' show confirm;
import '../components.dart' show Notice, toast;
import '../front/group_parts.dart';
import '../front/parts.dart';
import '../front/pushed_page.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../library_notice.dart' show openOwnerPlugins, openOwnerVideo;
import '../library_session.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import 'find.dart';
import 'row.dart';
import 'words.dart';

class BookFilmPage extends StatefulWidget {
  const BookFilmPage(this.session, this.book, this.films, {super.key});
  final LibrarySession session;
  final CoverRef book;
  final BookFilms films;

  @override
  State<BookFilmPage> createState() => _BookFilmPageState();
}

class _BookFilmPageState extends State<BookFilmPage> {
  ScreenLinks? linked;
  bool? offered;
  bool busy = false;
  Object? problem;

  BookFilms get films => widget.films;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) unawaited(_load());
    });
  }

  Future<void> _load() => _run(films.links);

  Future<bool> _run(Future<ScreenLinks> Function() work) async {
    if (busy) return false;
    setState(() => busy = true);
    var done = false;
    try {
      final after = await administering(
        context,
        films.door,
        context.words.screenReason,
        () async => (await work(), await films.offered()),
      );
      if (!mounted) return false;
      if (!after.opened) {
        if (linked == null) leavePage(context);
        return false;
      }
      final (links, any) = after.value!;
      setState(() {
        linked = links;
        offered = any;
        problem = null;
      });
      done = true;
    } on Object catch (error) {
      if (!mounted) return false;
      if (linked == null) {
        setState(() => problem = error);
      } else {
        toast(context, filmProblem(context, error));
      }
    } finally {
      if (mounted) setState(() => busy = false);
    }
    return done;
  }

  Future<void> _find([ScreenLink? link]) => findFilm(
    context,
    films,
    title: link?.film.title ?? widget.book.title,
    linked: link?.film.id,
    series: linked?.series,
    about: link?.about ?? ScreenLinkAbout.book,
    take: (choice) => _run(
      () => link == null ? films.add(choice) : films.change(link, choice),
    ),
  );

  Future<void> _remove(ScreenLink link) async {
    final sure = await confirm(
      context,
      (w) => w.screenRemoveAsk(link.film.title),
      (w) => w.screenRemoveNote,
      (w) => w.commonRemove,
      destructive: true,
    );
    if (sure && mounted) await _run(() => films.remove(link));
  }

  @override
  Widget build(BuildContext context) => PushedPage(
    ReachTop(
      heading: GroupTop(context.words.screenTitle),
      (context, status) => ListView(
        clipBehavior: Clip.none,
        padding: EdgeInsets.only(
          top: status,
          bottom: PhoneChrome.clearanceOf(context) + 24,
        ),
        children: [
          ListTitle(context.words.screenTitle, widget.book.title),
          gap(10),
          Center(child: SeatedCover(widget.session, widget.book, 150)),
          gap(26),
          ..._body(context),
        ],
      ),
    ),
  );

  List<Widget> _body(BuildContext context) {
    final w = context.words, found = linked;
    if (found == null) {
      return [
        if (problem case final error?)
          Notice(filmProblem(context, error), retry: _load)
        else
          const Center(child: CircularProgressIndicator.adaptive()),
      ];
    }
    return [
      for (final link in found.links) ...[
        _Linked(
          link,
          found.series,
          change: () => unawaited(_find(link)),
          remove: () => unawaited(_remove(link)),
          take: (film) => unawaited(
            _run(
              () => films.change(link, (
                about: link.about,
                film: film,
                named: null,
              )),
            ),
          ),
        ),
        gap(16),
      ],
      DetailGroup([
        DetailAction(
          Icons.add,
          found.links.isEmpty ? w.screenLinkOne : w.screenLinkMore,
          null,
          () => unawaited(_find()),
        ),
      ]),
      _Note(w.screenAbout),
      gap(22),
      DetailGroup([
        if (offered == true)
          DetailAction(
            Icons.people_outline,
            w.screenVideo,
            w.screenVideoNote,
            () => unawaited(openOwnerVideo(context, widget.session)),
          )
        else
          DetailAction(
            Icons.extension_outlined,
            w.musicGetPlugin,
            w.screenNoPlugin,
            () => unawaited(
              openOwnerPlugins(context, widget.session).then((_) => _load()),
            ),
          ),
      ]),
    ];
  }
}

class _Note extends StatelessWidget {
  const _Note(this.line);
  final String line;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(
      UiEdge.page + 16,
      8,
      UiEdge.page + 16,
      0,
    ),
    child: text(line, PhoneText.note.size, color: quiet(context)),
  );
}

class _Linked extends StatelessWidget {
  const _Linked(
    this.link,
    this.series, {
    required this.change,
    required this.remove,
    required this.take,
  });
  final ScreenLink link;
  final String? series;
  final VoidCallback change, remove;
  final ValueChanged<ScreenFilm> take;

  @override
  Widget build(BuildContext context) {
    final w = context.words, film = link.film;
    return DetailGroup([
      MergeSemantics(
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 13),
          child: Row(
            spacing: 14,
            children: [
              const FilmTile(52),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text(
                      film.title,
                      PhoneText.body.size,
                      weight: FontWeight.w600,
                      tracking: -.35,
                      lines: largeText(context) ? null : 2,
                    ),
                    gap(2),
                    text(
                      [
                        filmKind(w, film.kind),
                        if (film.year case final year?) '$year',
                        if (link.about == ScreenLinkAbout.series)
                          w.screenWholeSeries(series ?? ''),
                      ].join(' · '),
                      PhoneText.note.size,
                      color: quiet(context),
                    ),
                    gap(2),
                    text(
                      filmStanding(w, film),
                      PhoneText.note.size,
                      color: quiet(context),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
      for (final one in link.suggestions)
        DetailAction(
          Icons.help_outline,
          w.screenIsItThis(filmName(one.title, one.year)),
          filmStanding(w, one),
          () => take(one),
        ),
      DetailAction(Icons.search, w.screenChange, null, change),
      Press(
        w.screenRemove,
        remove,
        SizedBox(
          width: double.infinity,
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: 14),
            child: text(
              w.screenRemove,
              PhoneText.body.size,
              tracking: -.35,
              color: Tones.of(context).danger,
            ),
          ),
        ),
        radius: UiCorner.cell,
        grow: false,
      ),
    ]);
  }
}
