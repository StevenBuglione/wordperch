import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook_visuals/book_map.dart';
import '../../../domain/notebook_visuals/note_source.dart';
import '../../cover_tint.dart';
import 'chapter_slider.dart';
import 'copy.dart';
import 'look.dart';
import 'map_canvas.dart';
import 'thing_card.dart';

class BookMapController extends ChangeNotifier {
  BookMapController({this.chosen, this.chapter});
  String? chosen;
  int? chapter;

  void choose(String id) {
    if (chosen == id) return;
    chosen = id;
    notifyListeners();
  }

  void turnTo(int chapter) {
    if (this.chapter == chapter) return;
    this.chapter = chapter;
    notifyListeners();
  }

  void show(String id, int chapter) {
    if (chosen == id && this.chapter == chapter) return;
    chosen = id;
    this.chapter = chapter;
    notifyListeners();
  }
}

class BookMapView extends StatefulWidget {
  const BookMapView({
    required this.map,
    required this.tint,
    required this.copy,
    this.controller,
    this.open,
    super.key,
  });
  final BookMap map;
  final CoverTint tint;
  final NotebookCopy copy;
  final BookMapController? controller;
  final ValueChanged<List<NoteSource>>? open;

  @override
  State<BookMapView> createState() => _BookMapViewState();
}

class _BookMapViewState extends State<BookMapView> {
  BookMapController? own;
  MapFrame? frame;

  BookMapController get held =>
      widget.controller ?? (own ??= BookMapController());

  @override
  void dispose() {
    own?.dispose();
    frame?.dispose();
    super.dispose();
  }

  MapFrame _frame(BuildContext context, NotebookLook look, double width) {
    final scaler = MediaQuery.textScalerOf(context).clamp(maxScaleFactor: 1.4);
    final direction = Directionality.of(context);
    final old = frame;
    if (old != null &&
        old.matches(widget.map, look, width, scaler, direction)) {
      return old;
    }
    final next = MapFrame(
      map: widget.map,
      look: look,
      width: width,
      scaler: scaler,
      direction: direction,
    );
    if (old != null) {
      WidgetsBinding.instance.addPostFrameCallback((_) => old.dispose());
    }
    return frame = next;
  }

  @override
  Widget build(BuildContext context) {
    final map = widget.map;
    if (map.isEmpty) return const SizedBox.shrink();
    final look = NotebookLook.of(context, widget.tint);
    return LayoutBuilder(
      builder: (context, box) {
        final frame = _frame(context, look, box.maxWidth);
        final unlabelled = frame.unlabelled;
        return ListenableBuilder(
          listenable: held,
          builder: (context, _) {
            final chapter = (held.chapter ?? map.last).clamp(
              map.first,
              map.last,
            );
            final thing = map.thing(held.chosen) ?? map.main!;
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                MapCanvas(
                  frame: frame,
                  chapter: chapter,
                  chosen: thing.id,
                  choose: held.choose,
                  copy: widget.copy,
                ),
                if (map.changes)
                  Padding(
                    padding: const EdgeInsets.only(top: 4, bottom: 8),
                    child: ChapterSlider(
                      first: map.first,
                      last: map.last,
                      chapter: chapter,
                      turn: held.turnTo,
                      look: look,
                      copy: widget.copy,
                    ),
                  )
                else
                  const SizedBox(height: 12),
                ThingCard(
                  map: map,
                  thing: thing,
                  chapter: chapter,
                  unlabelled: unlabelled,
                  look: look,
                  copy: widget.copy,
                  open: widget.open,
                ),
              ],
            );
          },
        );
      },
    );
  }
}
