import 'package:flutter/widgets.dart';

import '../../ui/scroll_edge.dart';
import '../phone_chrome.dart';

class DockEdge extends StatelessWidget {
  const DockEdge({super.key});

  static const reach = 18.0;

  static double restOf(BuildContext context) =>
      PhoneChrome.clearanceOf(context) + reach + 26;

  @override
  Widget build(BuildContext context) {
    final below = PhoneChrome.backgroundOf(context).bottom;
    return Positioned(
      left: 0,
      right: 0,
      bottom: -below,
      height: below + PhoneChrome.clearanceOf(context) + reach,
      child: const ScrollEdge(top: false, shade: 1, blur: 5),
    );
  }
}
