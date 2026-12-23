import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/discovery.dart';
import '../../reader/book_material.dart';
import '../../reader/details.dart';
import '../../reader/original_file.dart';
import '../../reader/page_controls.dart';
import '../../reader/phone_book_panel.dart';
import '../../reader/phone_reading_dock.dart';
import '../../reader/settings/heading.dart';
import 'album.dart';
import 'card.dart';
import 'chapters.dart';
import 'owner.dart';
import 'picker.dart';
import 'rows.dart';
import 'sample.dart';
import 'stage.dart';

const musicScenes = {'music', 'musicBook', 'musicFolders'};

Element? _find<W extends Widget>(Element root) {
  Element? found;
  void visit(Element node) {
    if (node.widget is W) found = node;
    node.visitChildElements(visit);
  }

  visit(root);
  return found;
}

Future<BuildContext> _ready<W extends Widget>(BuildContext root) async {
  for (var tries = 0; tries < 80; tries++) {
    if (root.mounted) {
      if (_find<W>(root as Element) case final found?) return found;
    }
    await Future<void>.delayed(const Duration(milliseconds: 60));
  }
  throw StateError('The sample page did not open');
}

const _chapters = <int, ChapterMusic>{
  2: (choice: ChapterChoice.music, music: winterFerry),
  5: (choice: ChapterChoice.silence, music: null),
  6: (choice: ChapterChoice.music, music: rainOnGlass),
};

Future<void> showMusic(BuildContext root, String scene, String? step) async {
  if (scene == 'musicFolders') {
    final page = await _ready<Scaffold>(root);
    await Future<void>.delayed(const Duration(milliseconds: 600));
    if (!page.mounted) return;
    unawaited(
      openPreference<void>(page, MusicFoldersPage(empty: step == 'none')),
    );
    if (step != 'add') return;
    final folders = await _ready<MusicFoldersPage>(root);
    await Future<void>.delayed(const Duration(milliseconds: 500));
    if (folders.mounted) unawaited(chooseMusicFolder(folders));
    return;
  }
  final state = MusicState(
    music: switch (step) {
      'bare' => untitledTape,
      'emptyReader' || 'emptyOwner' || 'none' => null,
      _ => slowHarbour,
    },
    empty: step == 'emptyReader' || step == 'emptyOwner',
    owner: step == 'emptyOwner',
    sparse: step == 'bare',
    lost: step == 'gone',
    place: switch (step) {
      'speaker' || 'places' || 'gone' => 'Kitchen',
      _ => phonePlace,
    },
    chapters: _chapters,
  );
  if (step == 'paused') state.playing = false;
  if (scene == 'musicBook') {
    await _book(root, state);
    return;
  }
  final found = await _ready<PageControls>(root);
  await Future<void>.delayed(const Duration(milliseconds: 520));
  if (!found.mounted) return;
  final page = found.widget as PageControls;
  Future<void> stage([MusicCard? card]) =>
      Navigator.of(found).push(musicStage(MusicStage(page, state, card: card)));
  final card = switch (step) {
    'speaker' || 'bare' || 'gone' || 'card' || null => MusicCard(state),
    'places' => MusicCard(state, places: true),
    _ => null,
  };
  unawaited(stage(card));
  if (card != null || step == 'reading' || step == 'paused') return;
  await _ready<MusicStage>(root);
  if (!root.mounted) return;
  final dock = await _ready<PhoneReadingDock>(root);
  await Future<void>.delayed(const Duration(milliseconds: 200));
  if (!dock.mounted) return;
  switch (step) {
    case 'search' || 'nothing':
      unawaited(
        openMusic(dock, state, query: step == 'search' ? 'harb' : 'zither'),
      );
    case 'album' || 'chapters' || 'select':
      unawaited(openMusic(dock, state));
      final picker = await _ready<MusicPicker>(root);
      await Future<void>.delayed(const Duration(milliseconds: 460));
      if (!picker.mounted) return;
      unawaited(
        openInside<void>(
          picker,
          step == 'album'
              ? AlbumPage(
                  state,
                  paperLanterns,
                  purpose: 'Use for this book',
                  choose: (_) {},
                )
              : ChaptersPage(
                  state,
                  selecting: step == 'select' ? const {6, 7, 8} : const {},
                ),
        ),
      );
    default:
      unawaited(openMusic(dock, state));
  }
}

Future<void> _book(BuildContext root, MusicState state) async {
  final found = await _ready<BookDetails>(root);
  await Future<void>.delayed(const Duration(milliseconds: 700));
  if (!found.mounted) return;
  final page = found.widget as BookDetails;
  final details = Details.fromJson(
    await page.session.catalog.details(page.book.id),
  );
  if (!found.mounted) return;
  unawaited(
    showBookPanel<void>(
      found,
      PhoneBookPanel(
        page.session,
        2,
        () async => details,
        (context, v, tab) => tab == 1
            ? const SizedBox.shrink()
            : Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: 24,
                children: [
                  BookInformation(v, writer: (_) {}, series: null),
                  BookMusicRow(state, () => openMusic(context, state)),
                  OriginalFile(page.session.api, v.book),
                ],
              ),
      ),
    ),
  );
}
