import '../../domain/reading_models.dart';
import '../../domain/study_plan.dart';
import '../../domain/text_anchor.dart';

class StudyPlace {
  int cursor = 0;
  int? question;
  List<int> picks = [];
  int wordOffset = 0;
  ReadRange? word;
  double? rate;
  bool ended = false;
  bool paused = false;
  bool returnToEvidence = false;
  String category = 'source';
  int person = 0;
  final offsets = <(String, int), int>{};
  ComparisonPlace? compared;
  int first = 0, second = 0;
}

class ComparisonPlace {
  ComparisonPlace(this.model, this.plan);
  final ReadingModel model;
  final StudyPlan plan;
}
