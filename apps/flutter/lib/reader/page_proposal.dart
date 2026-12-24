import 'package:flutter/widgets.dart';

import 'destinations.dart';

typedef ProposedPage =
    Widget? Function(
      Destination place, {
      required bool searching,
      ScrollController? scroll,
    });

class PageProposal extends InheritedWidget {
  const PageProposal(this.page, {required super.child, super.key});
  final ProposedPage page;

  static Widget? of(
    BuildContext context,
    Destination place, {
    bool searching = false,
    ScrollController? scroll,
  }) => context.dependOnInheritedWidgetOfExactType<PageProposal>()?.page(
    place,
    searching: searching,
    scroll: scroll,
  );

  @override
  bool updateShouldNotify(PageProposal old) => old.page != page;
}
