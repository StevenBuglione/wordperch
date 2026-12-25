import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'bands.dart';
import 'follow.dart';
import 'glass.dart';

Future<T?> showCouchPanel<T>(
  BuildContext context, {
  required String dismiss,
  required WidgetBuilder builder,
  double width = 860,
}) {
  final flat = FlatGlass.at(context);
  return showGeneralDialog<T>(
    context: context,
    barrierDismissible: true,
    barrierLabel: dismiss,
    barrierColor: const Color(0x59000000),
    transitionDuration: MediaQuery.disableAnimationsOf(context)
        ? Duration.zero
        : const Duration(milliseconds: 360),
    pageBuilder: (context, _, _) => Align(
      alignment: AlignmentDirectional.centerEnd,
      child: Padding(
        padding: const EdgeInsets.all(36),
        child: SizedBox(
          width: width,
          height: double.infinity,
          child: FlatGlass(
            flat,
            child: CouchGlass(
              radius: 44,
              child: Material(
                type: MaterialType.transparency,
                child: ClipRRect(
                  borderRadius: BorderRadius.circular(44),
                  child: Builder(builder: builder),
                ),
              ),
            ),
          ),
        ),
      ),
    ),
    transitionBuilder: (context, animation, _, child) {
      final eased = CurvedAnimation(
        parent: animation,
        curve: Curves.easeOutCubic,
        reverseCurve: Curves.easeInCubic,
      );
      return FadeTransition(
        opacity: eased,
        child: SlideTransition(
          position: Tween(
            begin: const Offset(.09, 0),
            end: Offset.zero,
          ).animate(eased),
          child: child,
        ),
      );
    },
  );
}

class CouchPages extends StatefulWidget {
  const CouchPages({
    required this.child,
    this.padding = const EdgeInsets.fromLTRB(56, 52, 56, 60),
    super.key,
  });
  final Widget child;
  final EdgeInsets padding;

  @override
  State<CouchPages> createState() => _CouchPagesState();
}

class _CouchPagesState extends State<CouchPages> {
  final _scroll = ScrollController();

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (!CouchKeys.moves(event) || !CouchKeys.upright(event.logicalKey)) {
      return KeyEventResult.ignored;
    }
    if (_scroll.hasClients) {
      final position = _scroll.position;
      final down = event.logicalKey == LogicalKeyboardKey.arrowDown;
      final step = position.viewportDimension * .42;
      Follow.to(context, position, position.pixels + (down ? step : -step));
    }
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) => Focus(
    autofocus: true,
    onKeyEvent: _key,
    child: SingleChildScrollView(
      controller: _scroll,
      padding: widget.padding,
      child: widget.child,
    ),
  );
}
