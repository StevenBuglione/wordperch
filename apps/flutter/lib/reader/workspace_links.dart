import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/browse.dart';
import '../data/catalog.dart';
import '../data/free_models.dart';
import '../data/notes.dart';
import '../domain/ai_account.dart';
import '../domain/settings_map.dart';
import 'accessibility.dart';
import 'annotation_editor.dart';
import 'chat/terms.dart';
import 'collection_chrome.dart';
import 'collection_page.dart';
import 'collections/arrange.dart';
import 'collections/shelf_page.dart';
import 'components.dart';
import 'debrief.dart';
import 'device_style.dart';
import 'export_page.dart';
import 'finished_book.dart';
import 'home_settings.dart';
import 'i18n/language.dart';
import 'inbox.dart';
import 'intelligence/accounts.dart';
import 'library_session.dart';
import 'library_shelf_page.dart';
import 'note_history.dart';
import 'note_suggestions.dart';
import 'notes/passage_review.dart';
import 'notes/writing.dart';
import 'owner_page.dart' if (dart.library.js_interop) 'owner_web.dart';
import 'past_chapter.dart';
import 'remote_screen.dart';
import 'settings/frame.dart';
import 'settings/heading.dart';
import 'settings/reading.dart';
import 'shelves.dart';
import 'slots.dart';
import 'typefaces.dart';
import 'watch/history_page.dart';
import 'watch/phone_film.dart';
import 'watch/phone_shelf.dart';
import 'watch/words.dart';
import 'wide/settings.dart';
import 'wide/settings_start.dart';
import 'wide/steps.dart';

class WorkspaceLinks {
  WorkspaceLinks(
    this.context,
    this.session,
    this.open,
    this.read,
    this.hear,
    this.select,
    this.ask,
    this.settings,
    this.framed,
    this.collectionBar,
  );
  final WidgetBuilder collectionBar;
  final BuildContext context;
  final LibrarySession session;
  final BookAction open;
  final Future<void> Function(CatalogBook, [String?]) read;
  final Future<void> Function(CatalogBook) hear;
  final void Function(ReaderLocation) select;
  final void Function(ReaderLocation, CatalogBook?) ask;
  final Widget Function({String? initial}) settings;
  final Widget Function([SettingsStart? start]) framed;
  int _generation = 0;

  void cancel() => _generation++;

  Future<Annotation?> _note(String id, int version) async {
    Json? last;
    while (_generation == version && context.mounted) {
      final page = await session.notebook.page(last);
      final item = page.entries.where((e) => e['id'] == id).firstOrNull;
      if (item != null) {
        final book = item['bookId'] as String?;
        if (book == null) return null;
        final notes = await session.notes.all(book);
        return notes.where((n) => n.id == id).firstOrNull;
      }
      if (!page.more) return null;
      last = page.entries.last;
    }
    return null;
  }

  Future<CatalogBook> _pageOf(String id) async {
    try {
      return await session.catalog.book(id);
    } on ApiFailure catch (missing) {
      if (missing.status != 404) rethrow;
      final known = await session.catalog.details(id);
      return CatalogBook.fromJson(known['book'] as Json);
    }
  }

  Future<void> visit(
    ReaderLocation route, {
    String? scan,
    SignInLink? handoff,
  }) async {
    final version = ++_generation;
    bool active() => context.mounted && version == _generation;
    final id = route.id;
    void page(
      Widget content,
      String title, {
      bool still = false,
      ReaderLocation? at,
    }) {
      if (active()) {
        unawaited(
          showPage<void>(
            context,
            content,
            allowSnapshotting: !still,
            location: at ?? ReaderLocation(route.parts, title),
          ),
        );
      }
    }

    if (displayOf(context).roomy && !session.api.isDisplay) {
      if (settingsStart(session, open, route, scan: scan, handoff: handoff)
          case final start?) {
        return page(
          framed(start),
          PageSteps.base.title,
          still: true,
          at: PageSteps.base,
        );
      }
    }
    try {
      switch (route.key) {
        case 'library':
          select(route);
          if (libraryShelves.contains(id) && !displayOf(context).couch) {
            unawaited(
              showLibraryShelf(
                context,
                session,
                open,
                id!,
                read: read,
                bar: collectionBar,
              ),
            );
          }
        case 'home':
        case 'notebook':
        case 'search':
        case 'highlights':
          select(route);
        case 'debrief':
          final chapter = PastChapter.linked(route.parts);
          final name = chapter?.name(context.words) ?? '';
          if (id == null || chapter == null) return;
          final current = await session.catalog.book(id);
          if (!active()) return;
          page(
            Debrief(
              session,
              current,
              chapter,
              (href, at) => read(current, '$href#$at'),
            ),
            name,
          );
        case 'films':
          page(
            CollectionDock.browse(
              context,
              id == 'history'
                  ? FilmHistoryPage(session, open)
                  : PhoneFilmShelf(session, open),
              bar: collectionBar,
            ),
            id == 'history' ? 'Watch History' : 'Films',
          );
        case 'watch':
          if (id == null) return;
          final film = (await session.films.about(id)).card;
          if (!context.mounted || !active()) return;
          final title = filmName(context.words, film);
          page(
            CollectionDock.browse(
              context,
              PhoneFilm(session, id, title, open),
              bar: collectionBar,
            ),
            title,
          );
        case 'finished':
          if (id != null) page(FinishedBook(session, id), 'Finished');
        case 'book':
        case 'reader':
        case 'listen':
          if (id == null) return;
          final book = route.key == 'book'
              ? await _pageOf(id)
              : await session.catalog.book(id);
          if (!active()) return;
          if (route.key == 'book') {
            open(book);
          } else if (route.key == 'listen') {
            unawaited(hear(book));
          } else {
            unawaited(read(book, route.parts.elementAtOrNull(2)));
          }
        case 'series':
        case 'authors':
          select(route);
        case 'shelf':
          if (id == 'upnext') {
            page(Arrange(session, upNext: true), 'Up next');
          } else if ((id == 'shelf' || id == 'list') &&
              route.parts.length >= 3) {
            final title =
                route.parts.elementAtOrNull(3) ??
                (id == 'list' ? 'Reading list' : 'Shelf');
            page(
              CollectionDock.browse(
                context,
                ShelfPageView(
                  session,
                  open,
                  route.parts[2],
                  title,
                  list: id == 'list',
                ),
                bar: collectionBar,
              ),
              title,
            );
          } else if ((id == 'author' || id == 'series') &&
              route.parts.length >= 3) {
            final type = id == 'series' ? GroupType.series : GroupType.author;
            unawaited(
              showGroup(
                context,
                session,
                open,
                type,
                route.parts[2],
                bar: collectionBar,
                restored: ReaderLocation(
                  route.parts,
                  route.parts.elementAtOrNull(3) ??
                      (type == GroupType.author ? 'Author' : 'Series'),
                ),
              ),
            );
          }
        case 'chats':
        case 'ask':
          if (!session.reader.canAsk) return;
          final CatalogBook? book;
          if (route.key == 'ask' && id != null) {
            book = CatalogBook.fromJson(
              (await session.catalog.details(id))['book'] as Json,
            );
            if (book.id != id) return;
          } else {
            book = null;
          }
          if (active()) ask(route, book);
        case 'remote':
          if (id != null && !session.api.isDisplay) {
            page(RemoteScreen(session, id, 'TV'), 'Remote');
          }
        case 'inbox':
          if (active()) {
            unawaited(
              openPreference<void>(
                context,
                Inbox(session, open),
                location: route,
              ),
            );
          }
        case 'settings':
          final phone = displayOf(context).mobile;
          if (id == 'intelligence' &&
              session.reader.canAsk &&
              (!phone || handoff != null)) {
            page(IntelligenceAccounts(session, link: handoff), 'Intelligence');
          } else if (id == 'openrouter' &&
              session.reader.canAsk &&
              !session.api.isDisplay) {
            page(
              displayOf(context).roomy ? framed() : settings(),
              'Settings',
              still: displayOf(context).roomy,
            );
            await WidgetsBinding.instance.endOfFrame;
            if (context.mounted && active()) {
              await reviewTerms(
                context,
                FreeModels(session.api, session.reader.id),
                fromSettings: true,
              );
            }
          } else if (id == 'fonts') {
            page(Typefaces(session.fonts), 'Fonts');
          } else if (phone && id == 'devices') {
            page(devicesPage(session, code: scan), 'Devices');
          } else if (phone && (settingsLinks[id]?.administers ?? false)) {
            page(OwnerPage(session.access, reader: true), 'Your server');
          } else if (phone && settingsLinks.containsKey(id)) {
            page(settings(initial: id), 'Settings');
          } else if (id == 'home' && StyleScope.of(context) != null) {
            page(const HomeSettings(), 'Home');
          } else if (id == 'reading' && StyleScope.of(context) != null) {
            page(
              ReadingSettingsPage(
                fonts: session.fonts,
                downloads: session.downloads,
              ),
              'Reading',
            );
          } else if (id == 'accessibility' && StyleScope.of(context) != null) {
            page(const AccessibilityPage(), 'Accessibility');
          } else if (id == 'devices' && !session.api.isDisplay) {
            page(devicesPage(session, code: scan), 'Devices');
          } else if (active()) {
            unawaited(
              openSettingsMenu(
                context,
                settings(),
                ReaderLocation(route.parts, 'Settings'),
              ),
            );
          }
        case 'admin':
          if (session.access.holdsOwner) {
            page(
              OwnerPage(session.access, reader: true, initial: id),
              'Administration',
            );
          }
        case 'export':
          if (!session.api.isDisplay) page(ExportPage(session.api), 'Export');
        case 'note-suggestions':
          if (!session.api.isDisplay && active() && !displayOf(context).couch) {
            page(NoteSuggestions(session.notebook), 'Suggestions');
          }
        case 'place-notes':
          if (id != null && !session.api.isDisplay) {
            page(PassageReview(session.notebook, book: id), 'Place notes');
          }
        case 'finish-note':
          if (id == null || session.api.isDisplay) return;
          final drafts = await session.notebook.drafts();
          final draft = drafts.where((d) => d['id'] == id).firstOrNull;
          if (draft == null) throw const ApiFailure(404, 'missing_draft');
          if (!context.mounted || !active()) return;
          _edit(
            AnnotationEditor(session.notes, draft: Annotation.fromJson(draft)),
            ReaderLocation(route.parts, 'Finish note'),
          );
        case 'note-history':
          if (id == null || session.api.isDisplay) return;
          final item = await _note(id, version);
          if (item == null) throw const ApiFailure(404, 'missing_note');
          if (active()) {
            _edit(
              NoteHistory(session.notes, item),
              ReaderLocation(route.parts, 'Note history'),
            );
          }
      }
    } on Object catch (e) {
      if (context.mounted && active()) toast(context, humanError(e));
    }
  }

  void _edit(Widget page, ReaderLocation location) {
    select(const ReaderLocation(['notebook'], 'Notebook'));
    unawaited(
      showWriting(
        context,
        page,
        location: location,
        history: page is NoteHistory,
      ).then((edited) {
        if (context.mounted && edited == true) session.refresh();
      }),
    );
  }
}
