import 'package:material_ui/material_ui.dart';

import 'groups.dart';
import 'library_page.dart';
import 'library_parts.dart';
import 'series_page.dart';

class StackOpening extends StatefulWidget {
  const StackOpening({this.scroll, super.key});
  final ScrollController? scroll;

  static Route<void> route(FrontSeries series) => PageRouteBuilder(
    transitionDuration: const Duration(milliseconds: 420),
    reverseTransitionDuration: const Duration(milliseconds: 340),
    pageBuilder: (_, _, _) => FrontSeriesPage(series, flies: true),
    transitionsBuilder: (_, _, _, child) => child,
  );

  @override
  State<StackOpening> createState() => _StackOpeningState();
}

class _StackOpeningState extends State<StackOpening> {
  final heroes = MaterialApp.createMaterialHeroController();

  @override
  void dispose() {
    heroes.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => HeroControllerScope(
    controller: heroes,
    child: Navigator(
      clipBehavior: Clip.none,
      onGenerateRoute: (_) => PageRouteBuilder<void>(
        pageBuilder: (context, _, _) => StackOpener(
          open: (series) =>
              Navigator.of(context).push(StackOpening.route(series)),
          child: FrontLibrary(scroll: widget.scroll),
        ),
      ),
    ),
  );
}
