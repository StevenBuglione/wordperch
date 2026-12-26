import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/eased_text.dart';
import '../collection_chrome.dart';
import '../phone_chrome.dart';
import '../portrait_dock.dart';
import '../wide/nested.dart';

class PushedPage extends StatefulWidget {
  const PushedPage(this.child, {this.most = double.infinity, super.key});
  final Widget child;
  final double most;

  @override
  State<PushedPage> createState() => _PushedPageState();
}

class _PushedPageState extends State<PushedPage> {
  final _kept = GlobalKey();

  @override
  Widget build(BuildContext context) {
    final child = EasedText(KeyedSubtree(key: _kept, child: widget.child));
    if (WideBody.of(context) != null) return child;
    final edge = MediaQuery.paddingOf(context);
    final size = MediaQuery.sizeOf(context);
    final side = displayOf(context).roomy
        ? math.max(0.0, (size.width - widget.most) / 2)
        : 0.0;
    return Scaffold(
      backgroundColor: Tones.of(context).canvas,
      resizeToAvoidBottomInset: false,
      body: SafeArea(
        bottom: false,
        child: PhoneChrome(
          button: null,
          status: edge.top,
          backgroundInsets: EdgeInsets.symmetric(horizontal: side),
          clearance: CollectionChrome.of(context) == null
              ? edge.bottom
              : PortraitDock.floor(edge.bottom) + PortraitDock.expanded,
          child: side == 0
              ? child
              : Padding(
                  padding: EdgeInsets.symmetric(horizontal: side),
                  child: MediaQuery(
                    data: MediaQuery.of(
                      context,
                    ).copyWith(size: Size(size.width - 2 * side, size.height)),
                    child: child,
                  ),
                ),
        ),
      ),
    );
  }
}
