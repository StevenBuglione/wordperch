import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../kit.dart';
import '../features/accounts/account_routes.dart';
import '../features/accounts/profile.dart';
import '../features/ask/agent_tools.dart';
import '../features/ask/ask.dart';
import '../features/ask/companion.dart';
import '../features/ask/history.dart';
import '../features/ask/preview_voice.dart';
import '../features/ask/reading_reply.dart';
import '../features/ideas/discovery.dart';
import '../features/ideas/discussion.dart';
import '../features/library/author.dart';
import '../features/library/browse_tools.dart';
import '../features/library/details.dart';
import '../features/library/home.dart';
import '../features/library/library_page.dart';
import '../features/library/library_tools.dart';
import '../features/library/search_page.dart';
import '../features/library/series.dart';
import '../features/notebook/note_tools.dart';
import '../features/reader/player.dart';
import '../features/reader/reader.dart';
import '../features/reader/reading_tools.dart';
import '../features/study/explorer.dart';
import '../features/study/practice.dart';
import '../features/study/quiz.dart';
import '../features/study/recap.dart';
import '../notebook.dart';
import '../presets.dart';
import 'chrome.dart';
import 'destination.dart';
import 'navigation.dart';

final reviewLinks = {
  for (final d in [
    ...accountRoutes,
    ...Destination.values.where((p) => p.area == Area.live),
    ...noteTools,
    ...quizRoutes,
    ...recapRoutes,
    ...Destination.values.where((p) => p.area == Area.practise),
    ...libraryTools,
    ...agentTools,
    ...Destination.values.where((p) => p.area == Area.chat),
    Destination.chats,
    ...explorerRoutes,
    ...readingTools,
    Destination.genre,
    Destination.scan,
    Destination.collection,
    Destination.along,
    Destination.listen,
    Destination.player,
    Destination.sound,
    Destination.timer,
    Destination.page,
    Destination.home,
    Destination.libraryPage,
    Destination.find,
    Destination.detail,
    Destination.series,
    Destination.author,
    Destination.audio,
    Destination.podcast,
    Destination.mix,
    Destination.fresh,
    Destination.focus,
    Destination.wrist,
    Destination.drive,
    Destination.sceneAsk,
    Destination.sceneChat,
    Destination.books,
    Destination.editor,
    Destination.outline,
    Destination.block,
  ])
    d.name: d,
};

class RouteHost extends StatelessWidget {
  const RouteHost(this.display, {super.key, this.tv = false});
  final Display? display;
  final bool tv;
  @override
  Widget build(BuildContext context) {
    final nav = context.watch<AppNavigation>();
    final size = MediaQuery.sizeOf(context);
    final insets = MediaQuery.viewPaddingOf(context);
    final d =
        display ??
        Display.fromSize(
          size.width,
          size.height,
          top: insets.top,
          bottom: insets.bottom,
          side: insets.right,
          tv: tv,
        );
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.escape): nav.back,
        const SingleActivator(LogicalKeyboardKey.goBack): nav.back,
      },
      child: Stack(
        fit: StackFit.expand,
        children: [
          for (final branch in Branch.values)
            if (nav.stack(branch).isNotEmpty)
              _StackHost(d, branch, nav, key: ValueKey((nav.revision, branch))),
        ],
      ),
    );
  }
}

class _StackHost extends StatefulWidget {
  const _StackHost(this.d, this.branch, this.nav, {super.key});
  final Display d;
  final Branch branch;
  final AppNavigation nav;
  @override
  State<_StackHost> createState() => _StackHostState();
}

class _StackHostState extends State<_StackHost> {
  final navigator = GlobalKey<NavigatorState>();
  final hero = MaterialApp.createMaterialHeroController();
  bool nested = false;
  void handleBack() {
    final current = navigator.currentState;
    if (current != null && current.canPop()) {
      current.pop();
    } else {
      widget.nav.back();
    }
  }

  @override
  Widget build(BuildContext context) {
    final nav = widget.nav;
    final active = widget.branch == nav.active;
    final stack = nav.stack(widget.branch);
    final reduced = MediaQuery.disableAnimationsOf(context);
    return Offstage(
      offstage: !active,
      child: TickerMode(
        enabled: active,
        child: ExcludeFocus(
          excluding: !active,
          child: HeroControllerScope(
            controller: hero,
            child: PopScope(
              canPop: !active || (!nav.canPop && !nested),
              onPopInvokedWithResult: (didPop, _) {
                if (!didPop && active) handleBack();
              },
              child: NotificationListener<NavigationNotification>(
                onNotification: (event) {
                  if (nested != event.canHandlePop) {
                    setState(() => nested = event.canHandlePop);
                  }
                  return true;
                },
                child: Navigator(
                  key: navigator,
                  pages: [
                    for (final v in stack) _VisitPage(v, widget.d, reduced),
                  ],
                  onDidRemovePage: (page) {
                    if (active &&
                        page.key == ObjectKey(nav.current) &&
                        nav.canPop) {
                      nav.back();
                    }
                  },
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _VisitPage extends Page<void> {
  _VisitPage(this.visit, this.d, this.reduced)
    : super(key: ObjectKey(visit), name: visit.target.name);
  final Visit visit;
  final Display d;
  final bool reduced;
  @override
  Route<void> createRoute(BuildContext context) {
    final ms = reduced
        ? 0
        : visit.target == Destination.detail
        ? 480
        : 245;
    return PageRouteBuilder<void>(
      settings: this,
      opaque: visit.target != Destination.profile,
      transitionDuration: Duration(milliseconds: ms),
      reverseTransitionDuration: Duration(milliseconds: ms),
      transitionsBuilder: (_, a, _, child) => FadeTransition(
        opacity: a.drive(CurveTween(curve: curve)),
        child: child,
      ),
      pageBuilder: (c, _, _) => const _VisitBody(),
    );
  }
}

class _VisitBody extends StatelessWidget {
  const _VisitBody();
  @override
  Widget build(BuildContext context) {
    final page = ModalRoute.settingsOf(context)! as _VisitPage;
    final v = page.visit;
    final nav = context.read<AppNavigation>();
    final data = nav.data;
    final d = v.scene == null ? page.d : page.d.forScene(v.scene!);
    if (v.target.requiresAdmin && !context.read<Profile>().admin ||
        (v.target.personal || privateIdeas.contains(v.target)) && d.couch) {
      return PrivateHandoff(d, v.target);
    }
    if (v.target == Destination.profile) {
      return Material(
        type: MaterialType.transparency,
        child: AccountScreen(d, v.target),
      );
    }
    final child = switch (v.target) {
      final dest when dest.area == Area.live => Discussion(d, v.idea!),
      final dest when accountRoutes.contains(dest) => AccountScreen(
        d,
        v.target,
      ),
      final dest when libraryTools.contains(dest) => LibraryTools(d, dest),
      Destination.home => Home(d),
      Destination.fresh => LibraryPage(d, fresh: true),
      Destination.mix => Home(d, mix: true),
      Destination.libraryPage => LibraryPage(d),
      Destination.find => SearchPage(d, seriesOnly: v.key == 'series'),
      Destination.detail => Details(d, v.id),
      Destination.author => AuthorPage(d, v.id, filter: v.key),
      Destination.series => SeriesPage(
        d,
        data.catalog.books[v.id].series == null ? 15 : v.id,
      ),
      Destination.audio || Destination.podcast => Details(
        d,
        v.target == Destination.audio ? v.id.clamp(0, 2) : v.id.clamp(3, 5),
        audio: true,
      ),
      Destination.genre ||
      Destination.scan ||
      Destination.collection => BrowseTools(d, v.target, collection: v.key),
      Destination.player when v.key != null => ListenPage(
        d,
        v.id.clamp(0, 5),
        part: (int.tryParse(v.key ?? '') ?? 0).clamp(0, 2),
      ),
      Destination.sound || Destination.timer => SoundOptions(
        d,
        timer: v.target == Destination.timer,
      ),
      Destination.wrist ||
      Destination.drive ||
      Destination.focus ||
      Destination.listen ||
      Destination.player ||
      Destination.along ||
      Destination.page => Reader(d, v),
      final dest when agentTools.contains(dest) => AgentTools(d, dest),
      Destination.sceneExplain => ReadingReply(d, v),
      Destination.sceneVoice || Destination.sceneListen => PreviewVoice(
        d,
        v.target == Destination.sceneListen
            ? VoiceStage.speaking
            : v.key == 'end'
            ? VoiceStage.review
            : VoiceStage.listening,
      ),
      Destination.scenePair ||
      Destination.sceneRemote ||
      Destination.sceneHandoff => Companion(
        d,
        v.target == Destination.sceneHandoff
            ? RemoteView.study
            : switch (v.key) {
                'consent' => RemoteView.consent,
                'preview' => RemoteView.confirm,
                'passage' => RemoteView.passage,
                _ =>
                  v.target == Destination.sceneRemote
                      ? RemoteView.connected
                      : RemoteView.invite,
              },
      ),
      Destination.sceneHistory => Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 680),
          child: SingleChildScrollView(
            padding: EdgeInsets.fromLTRB(20, d.top + 12, 20, d.bottom + 12),
            child: Column(
              children: [
                Row(
                  children: [
                    circle('Back', Icons.chevron_left, nav.back),
                    gap(12),
                    text('Recent chats', 22, bold: true),
                  ],
                ),
                HistoryList(d),
              ],
            ),
          ),
        ),
      ),
      final dest when dest == Destination.chats || dest.area == Area.chat =>
        Ask(
          d,
          data,
          nav.open,
          nav.back,
          panel: v.target,
          sample: v.key,
          answered: {
            Destination.sceneChat,
            Destination.sceneModels,
            Destination.sceneCatalog,
            Destination.sceneSource,
            Destination.sceneNote,
          }.contains(v.target),
        ),
      Destination.books ||
      Destination.editor ||
      Destination.outline ||
      Destination.block => Notebook(
        d,
        data,
        nav.open,
        nav.back,
        blank: v.scene == Scene.blank,
        panel: v.target,
        sample: v.key,
        chrome: (content) => AppChrome(v, d, content),
        present: context.select<AppNavigation, bool>((n) => n.current == v),
      ),
      final dest when quizRoutes.contains(dest) => Quiz(d, dest),
      final dest when recapRoutes.contains(dest) => Recap(d, v),
      final dest when dest.area == Area.practise => Practice(d, dest),
      final dest when noteTools.contains(dest) => NoteTools(d, dest),
      final page when explorerRoutes.contains(page) => Explorer(d, page, v.id),
      final item when readingTools.contains(item) => ReadingTools(d, item),
      _ => throw StateError('Unregistered destination ${v.target.name}'),
    };
    return child is Notebook ? child : AppChrome(v, d, child);
  }
}
