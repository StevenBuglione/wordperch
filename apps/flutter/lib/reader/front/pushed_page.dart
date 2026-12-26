import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/eased_text.dart';
import '../collection_chrome.dart';
import '../phone_chrome.dart';
import '../portrait_dock.dart';
import '../wide/nested.dart';

class PushedPage extends StatelessWidget {
  const PushedPage(this.child, {super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    if (WideBody.of(context) != null) return EasedText(child);
    final edge = MediaQuery.paddingOf(context);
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
              : PortraitDock.floor(edge.bottom) + PortraitDock.expanded,
          child: EasedText(child),
        ),
      ),
    );
  }
}
