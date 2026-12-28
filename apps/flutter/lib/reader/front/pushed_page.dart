import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/eased_text.dart';
import '../../ui/said_afresh.dart';
import '../collection_chrome.dart';
import '../landscape_dock.dart';
import '../phone_chrome.dart';
import '../portrait_dock.dart';
import '../wide/beside.dart';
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
    final child = EasedText(SaidAfresh(key: _kept, child: widget.child));
    if (WideBody.of(context) != null || BesideList.of(context) != null) {
      return child;
    }
    final around = MediaQuery.of(context);
    final edge = around.padding;
    final short = displayOf(context).short;
    final free = around.size.width - edge.horizontal;
    final side = displayOf(context).roomy
        ? math.max(0.0, (free - widget.most) / 2)
        : 0.0;
    return Scaffold(
      backgroundColor: Tones.of(context).canvas,
      resizeToAvoidBottomInset: false,
      body: SafeArea(
        bottom: false,
        child: PhoneChrome(
          button: null,
          status: edge.top,
          clearance: CollectionChrome.of(context) == null
              ? edge.bottom
              : short
              ? edge.bottom + LandscapeDock.taken
              : PortraitDock.floor(edge.bottom) + PortraitDock.expanded,
          backgroundInsets: EdgeInsets.only(
            left: edge.left + side,
            right: edge.right + side,
          ),
          child: Padding(
            padding: EdgeInsets.symmetric(horizontal: side),
            child: Builder(
              builder: (context) => MediaQuery(
                data: MediaQuery.of(
                  context,
                ).copyWith(size: Size(free - 2 * side, around.size.height)),
                child: child,
              ),
            ),
          ),
        ),
      ),
    );
  }
}
