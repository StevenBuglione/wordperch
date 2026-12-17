import '../../domain/study_plan.dart';
import '../../domain/reading_models.dart';
import '../../domain/text_anchor.dart';

/// Presentation state only. A return from a passage uses the previous
/// operation's read-only restore endpoint before displaying any text.
class StudyPlace {
  int cursor = 0;
  int? question;
  int wordOffset = 0;
  ReadRange? word;
  double? rate;
  bool ended = false;
  bool paused = false;
  bool returnToEvidence = false;
  String category = 'source';
  int person = 0;
  final offsets = <(String, int), int>{};
  StudyPlan? highlight;
  ComparisonPlace? compared;
  int first = 0, second = 0;
}

class ComparisonPlace {
  ComparisonPlace(this.model, this.plan);
  final ReadingModel model;
  final StudyPlan plan;
}
