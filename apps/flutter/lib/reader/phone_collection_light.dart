import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import 'artwork.dart';
import 'book_scroll_edge.dart';
import 'collection_chrome.dart';
import 'library_session.dart';
import 'portrait_dock.dart';

class PhoneCollectionLight extends StatelessWidget {
  const PhoneCollectionLight({
    required this.inset,
    required this.session,
    required this.focus,
    required this.series,
    required this.scroll,
    required this.child,
    super.key,
  });

  final double inset;
  final LibrarySession session;
  final CatalogBook? focus;
  final bool series;
  final ScrollController scroll;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final bar =
        CollectionChrome.of(context) != null &&
        MediaQuery.viewInsetsOf(context).bottom == 0;
    final shade = !series && Tones.of(context) == Tones.phoneDark;
    return BookLight(
      session,
      AccessScope.opaque(context) || Tones.of(context) == Tones.contrast
          ? null
          : focus,
      dim: .09,
      navigation: true,
      detailsScroll: scroll,
      Stack(
        fit: StackFit.expand,
        children: [
          if (shade)
            const DecoratedBox(
              decoration: BoxDecoration(
                gradient: LinearGradient(
                  begin: Alignment.topCenter,
                  end: Alignment.bottomCenter,
                  colors: [
                    Color(0x6b000000),
                    Color(0xa3000000),
                    Color(0x00000000),
                  ],
                  stops: [0, .29, .75],
                ),
              ),
            ),
          DockContent(
            clearance: bar
                ? MediaQuery.paddingOf(context).bottom + PortraitDock.lift
                : 0,
            child: SafeArea(top: false, child: child),
          ),
          Positioned(
            top: 0,
            left: 0,
            right: 0,
            height: 102 + inset,
            child: BookScrollEdge.behindToolbar(scroll, inset: inset),
          ),
        ],
      ),
    );
  }
}
