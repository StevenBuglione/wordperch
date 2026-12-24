import 'package:material_ui/material_ui.dart';

import '../../domain/notebook_visuals/finished_book.dart';
import '../../domain/notebook_visuals/note_sheet.dart';
import '../../domain/notebook_visuals/tidying.dart';
import 'sample_essay.dart';
import 'sample_novel.dart';
import 'sample_sparse.dart';
import 'sample_stress.dart';

typedef SpokenSample = ({String said, String note});

class NotebookSample {
  const NotebookSample({
    required this.title,
    required this.place,
    required this.primary,
    required this.accent,
    required this.finished,
    required this.scraps,
    required this.tidied,
    required this.spoken,
    required this.sheet,
    required this.rules,
    required this.suggestion,
  });
  final String title, place, suggestion;
  final HSLColor primary, accent;
  final FinishedBook finished;
  final List<Scrap> scraps;
  final List<TidiedNote> tidied;
  final List<SpokenSample> spoken;
  final SheetNote sheet;
  final List<NoteRule> rules;
}

final notebookSamples = <String, NotebookSample>{
  'novel': novelSample,
  'essay': essaySample,
  'sparse': sparseSample,
  'stress': stressSample,
};
