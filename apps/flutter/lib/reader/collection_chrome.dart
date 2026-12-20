import 'package:flutter/material.dart';

import '../data/location.dart';
import '../ui/adaptive.dart';
import 'phone_bar.dart';
import 'portrait_dock.dart';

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

class CollectionDock extends StatelessWidget {
  const CollectionDock(this.bar, {required this.child, super.key});
  final WidgetBuilder bar;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final display = displayOf(context);
    final visible =
        display.mobile &&
        !display.short &&
        MediaQuery.viewInsetsOf(context).bottom == 0;
    final inset = MediaQuery.paddingOf(context).bottom;
    final edge = PortraitDock.edge(display.w);
    return CollectionChrome(
      bar,
      jacketSource: display.mobile && !display.short
          ? ModalRoute.settingsOf(context)?.arguments
          : null,
      child: Stack(
        fit: StackFit.expand,
        children: [
          child,
          if (visible) ...[
            Positioned(
              left: 0,
              right: 0,
              bottom: 0,
              height: inset + 98,
              child: const PhoneBarFade(overText: true),
            ),
            Positioned(
              bottom: inset >= 18 ? inset : inset + 10,
              left: edge,
              right: edge,
              child: Center(
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 440),
                  child: Builder(builder: bar),
                ),
              ),
            ),
          ],
        ],
      ),
    );
  }
}
