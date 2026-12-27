import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/eased_text.dart';
import '../collection_chrome.dart';
import '../landscape_dock.dart';
import '../phone_chrome.dart';
import '../portrait_dock.dart';
import '../wide/beside.dart';
import '../wide/nested.dart';

class PushedPage extends StatefulWidget {
  const PushedPage(this.child, {super.key});
  final Widget child;

  @override
  State<PushedPage> createState() => _PushedPageState();
}

class _PushedPageState extends State<PushedPage> {
  final _kept = GlobalKey();

  @override
  Widget build(BuildContext context) {
    final child = EasedText(KeyedSubtree(key: _kept, child: widget.child));
    if (WideBody.of(context) != null || BesideList.of(context) != null) {
      return child;
    }
    final around = MediaQuery.of(context);
    final edge = around.padding;
    final short = displayOf(context).short;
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
          backgroundInsets: EdgeInsets.only(left: edge.left, right: edge.right),
          child: Builder(
            builder: (context) => MediaQuery(
              data: MediaQuery.of(context).copyWith(
                size: Size(
                  around.size.width - edge.horizontal,
                  around.size.height,
                ),
              ),
              child: child,
            ),
          ),
        ),
      ),
    );
  }
}
