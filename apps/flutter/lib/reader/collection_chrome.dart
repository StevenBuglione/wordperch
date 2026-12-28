import 'package:material_ui/material_ui.dart';

import '../data/location.dart';
import '../ui/adaptive.dart';
import '../ui/said_afresh.dart';
import '../ui/tokens.dart';
import 'dock_scroll.dart';
import 'landscape_dock.dart';
import 'phone_chrome.dart';
import 'portrait_dock.dart';
import 'wide/nested.dart';
import 'wide/room.dart';

class CollectionChrome extends InheritedWidget {
  const CollectionChrome(
    this.bar, {
    required super.child,
    this.jacketSource,
    this.removedBook,
    super.key,
  });
  final Object? jacketSource;
  final ReaderLocation? removedBook;

  Key? sourceKey(String id) =>
      removedBook?.id == id ? ObjectKey(removedBook) : null;

  final WidgetBuilder bar;

  static WidgetBuilder? of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<CollectionChrome>()?.bar;

  static Widget carry(BuildContext context, Widget child) {
    final bar = of(context);
    return bar == null ? child : CollectionChrome(bar, child: child);
  }

  @override
  bool updateShouldNotify(CollectionChrome oldWidget) =>
      bar != oldWidget.bar ||
      jacketSource != oldWidget.jacketSource ||
      removedBook != oldWidget.removedBook;
}

class CollectionClearance extends StatelessWidget {
  const CollectionClearance({super.key});

  @override
  Widget build(BuildContext context) {
    final display = displayOf(context);
    final safe = MediaQuery.paddingOf(context).bottom;
    if (!display.mobile || MediaQuery.viewInsetsOf(context).bottom > 0) {
      return const SizedBox.shrink();
    }
    if (display.roomy) {
      return SizedBox(height: PhoneChrome.clearanceOf(context) + 24);
    }
    if (CollectionChrome.of(context) == null) return SizedBox(height: safe);
    return SizedBox(
      height: display.short
          ? safe + LandscapeDock.taken
          : PortraitDock.floor(safe) + PortraitDock.expanded + 24,
    );
  }
}

class _AboveBar extends StatelessWidget {
  const _AboveBar(this.page);
  final Widget page;

  @override
  Widget build(BuildContext context) {
    final around = MediaQuery.of(context);
    return MediaQuery(
      data: around.copyWith(
        padding: around.padding.copyWith(
          bottom: PhoneChrome.clearanceOf(context),
        ),
      ),
      child: page,
    );
  }
}

class CollectionDock extends StatefulWidget {
  static Widget browse(
    BuildContext context,
    Widget child, {
    WidgetBuilder? bar,
    HeldSeat? seat,
  }) {
    final dock = bar ?? CollectionChrome.of(context);
    return dock == null || !displayOf(context).mobile
        ? child
        : CollectionDock(dock, seat: seat, child: child);
  }

  static Widget beside(
    BuildContext context,
    Widget child, {
    WidgetBuilder? bar,
  }) {
    final dock = bar ?? CollectionChrome.of(context);
    return dock == null || !displayOf(context).mobile
        ? child
        : CollectionDock(dock, wideOnly: true, child: child);
  }

  const CollectionDock(
    this.bar, {
    required this.child,
    this.seat,
    this.wideOnly = false,
    super.key,
  });
  final WidgetBuilder bar;
  final bool wideOnly;
  final HeldSeat? seat;
  final Widget child;

  @override
  State<CollectionDock> createState() => _CollectionDockState();
}

class _CollectionDockState extends State<CollectionDock> {
  final _page = GlobalKey();
  WidgetBuilder get bar => widget.bar;

  @override
  Widget build(BuildContext context) {
    final display = displayOf(context);
    final page = SaidAfresh(key: _page, child: widget.child);
    final child = widget.wideOnly && display.roomy ? _AboveBar(page) : page;
    if (display.roomy) {
      return CollectionChrome(
        bar,
        jacketSource: ModalRoute.settingsOf(context)?.arguments,
        child: WideBody(
          child,
          seat: widget.seat,
          child: Builder(builder: bar),
        ),
      );
    }
    if (widget.wideOnly) return child;
    final visible =
        display.mobile && MediaQuery.viewInsetsOf(context).bottom == 0;
    final safe = MediaQuery.paddingOf(context);
    final inset = safe.bottom;
    final edge = display.short ? UiEdge.page : PortraitDock.edge(display.w);
    return CollectionChrome(
      bar,
      jacketSource: display.mobile
          ? ModalRoute.settingsOf(context)?.arguments
          : null,
      child: DockScroll(
        child: Stack(
          fit: StackFit.expand,
          children: [
            DockScroll.content(child),
            if (visible)
              Positioned(
                bottom: display.short
                    ? inset + LandscapeDock.bottom
                    : PortraitDock.floor(inset),
                left: safe.left + edge,
                right: safe.right + edge,
                child: Center(
                  child: ConstrainedBox(
                    constraints: BoxConstraints(
                      maxWidth: display.short
                          ? LandscapeDock.limit
                          : PortraitDock.limit,
                    ),
                    child: Material(
                      type: MaterialType.transparency,
                      child: Builder(builder: bar),
                    ),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}
