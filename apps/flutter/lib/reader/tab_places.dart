import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import 'navigation.dart';
import 'sound_room.dart';
import 'swiped_page.dart';

class StayingPage extends StatelessWidget {
  StayingPage(this.child) : super(key: GlobalKey());
  final Widget child;

  static StayingPage? of(Route<dynamic> route) {
    if (route is! ModalRoute<dynamic>) return null;
    StayingPage? found;
    void look(Element element) {
      if (found != null) return;
      if (element.widget case final StayingPage page) {
        found = page;
      } else {
        element.visitChildren(look);
      }
    }

    route.subtreeContext?.visitChildElements(look);
    return found;
  }

  @override
  Widget build(BuildContext context) => _SaidAfresh(child: SoundRoom(child));
}

class _SaidAfresh extends SingleChildRenderObjectWidget {
  const _SaidAfresh({super.child});

  @override
  RenderObject createRenderObject(BuildContext context) => _RenderSaidAfresh();
}

class _RenderSaidAfresh extends RenderProxyBox {
  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    clearSemantics();
    markNeedsSemanticsUpdate();
  }
}

typedef KeptPage = ({
  StayingPage page,
  RouteSettings settings,
  bool slides,
  Duration leaves,
});

class TabPlaces extends ChangeNotifier {
  final _kept = <String, List<KeptPage>>{};
  OverlayEntry? _room;

  bool holds(String tab) => _kept.containsKey(tab);

  bool leave(NavigatorState nav, String tab, ReaderNavigation routes) {
    final above = routes.above, base = routes.base;
    final pages = <KeptPage>[];
    for (final route in above) {
      final page = StayingPage.of(route);
      final place = route.settings.arguments;
      if (route is! PageRoute<dynamic> ||
          page == null ||
          place is! ReaderLocation ||
          ReaderNavigation.settled(place.key)) {
        return false;
      }
      pages.add((
        page: page,
        settings: route.settings,
        slides: route is SwipedPage<dynamic>,
        leaves: route.reverseTransitionDuration,
      ));
    }
    if (pages.isEmpty || base == null) return false;
    _open(nav, base);
    _kept[tab] = pages;
    notifyListeners();
    above.forEach(nav.removeRoute);
    return true;
  }

  List<KeptPage>? take(String tab) {
    final pages = _kept.remove(tab);
    if (pages != null) notifyListeners();
    return pages;
  }

  static void back(NavigatorState nav, List<KeptPage> pages) {
    for (final kept in pages) {
      nav
          .push<Object?>(
            kept.slides
                ? _ReturnedSlide(
                    kept,
                    still: MediaQuery.disableAnimationsOf(nav.context),
                  )
                : _ReturnedPage(kept),
          )
          .ignore();
    }
  }

  void _open(NavigatorState nav, Route<dynamic> base) {
    if (_room != null) return;
    final room = _room = OverlayEntry(
      maintainState: true,
      builder: (_) => Offstage(
        child: TickerMode(enabled: false, child: _WaitingRoom(this)),
      ),
    );
    nav.overlay!.insert(room, above: base.overlayEntries.last);
  }

  @override
  void dispose() {
    _room
      ?..remove()
      ..dispose();
    super.dispose();
  }
}

mixin _Returned on PageRoute<Object?> {
  bool _covers = true;
  Duration get leaves;

  @override
  Duration get transitionDuration => Duration.zero;

  @override
  Duration get reverseTransitionDuration => leaves;

  @override
  bool get opaque => _covers;

  @override
  TickerFuture didPush() {
    _covers = false;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _covers = true;
      if (isActive) overlayEntries.first.opaque = true;
    });
    return super.didPush();
  }
}

class _ReturnedPage extends MaterialPageRoute<Object?> with _Returned {
  _ReturnedPage(KeptPage kept)
    : leaves = kept.leaves,
      super(
        builder: (_) => kept.page,
        settings: kept.settings,
        allowSnapshotting: false,
      );

  @override
  final Duration leaves;
}

class _ReturnedSlide extends SwipedRoute<Object?> with _Returned {
  _ReturnedSlide(KeptPage kept, {required super.still})
    : leaves = kept.leaves,
      super(
        builder: (_) => kept.page,
        settings: kept.settings,
        allowSnapshotting: false,
      );

  @override
  final Duration leaves;
}

class _WaitingRoom extends StatelessWidget {
  const _WaitingRoom(this.places);
  final TabPlaces places;

  static Route<void> _still(Widget child) => PageRouteBuilder(
    opaque: false,
    transitionDuration: Duration.zero,
    reverseTransitionDuration: Duration.zero,
    pageBuilder: (_, _, _) => child,
  );

  @override
  Widget build(BuildContext context) =>
      NotificationListener<NavigationNotification>(
        onNotification: (_) => true,
        child: HeroControllerScope.none(
          child: Navigator(
            requestFocus: false,
            onGenerateInitialRoutes: (_, _) => [
              _still(
                ListenableBuilder(
                  listenable: places,
                  builder: (_, _) => Stack(
                    fit: StackFit.expand,
                    children: [
                      for (final pages in places._kept.values)
                        for (final kept in pages) kept.page,
                    ],
                  ),
                ),
              ),
              _still(const SizedBox.shrink()),
            ],
          ),
        ),
      );
}
