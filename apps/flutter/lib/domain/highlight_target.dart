import 'package:collection/collection.dart';
import '../data/api.dart' show Json;
import '../data/computer_links.dart' show Choice, samplePassage;
import 'study_page.dart';
import 'study_plan.dart';
import 'study_quality.dart';

/// The enrolled route determines recipient and billing. A label alone cannot
/// promote an offline preview to a plan request.
enum HighlightTarget {
  practice('practice:', 'companion-practice'),
  sample('notes-sample:', 'notes-sample'),
  chatgpt('notes-chatgpt:', 'openai'),
  personal('passage-plan:', 'openai');

  const HighlightTarget(this.prefix, this.destination);
  final String prefix, destination;
  bool get live => this == chatgpt || this == personal;
  bool get fixed => this == sample || this == chatgpt;
  String get recipient => live ? 'OpenAI' : 'My computer';
  String get billing => live ? 'chatgpt-plan' : 'none';
  static HighlightTarget? of(String id) =>
      values.firstWhereOrNull((t) => id.startsWith(t.prefix));
  static final _token = RegExp(r'^[a-zA-Z0-9_-]{43}$');
  static final _letters = RegExp(r'\p{L}', unicode: true);
  static final _allowed = RegExp(r'^[\p{L}\p{Nd} ._+():/\-]+$', unicode: true);
  bool accepts(Choice choice) {
    final label = choice.label;
    return choice.id.startsWith(prefix) &&
        _token.hasMatch(choice.id.substring(prefix.length)) &&
        label.length <= 100 &&
        label.trim() == label &&
        _letters.hasMatch(label) &&
        _allowed.hasMatch(label) &&
        !label.contains('://') &&
        (this != practice || label == 'Practice reader');
  }

  bool matches(StudyPlan plan, Choice choice, Json source) =>
      accepts(choice) &&
      (!fixed || source['quote'] == samplePassage) &&
      plan.task == 'explain' &&
      plan.preparation.trim().isNotEmpty &&
      plan.modelId == choice.id &&
      plan.model == choice.label &&
      plan.destination == destination &&
      plan.recipient == recipient &&
      plan.billing == billing;

  bool approves(StudyPlan plan, Choice choice, Json source, String operation) {
    final page = plan.preview;
    return matches(plan, choice, source) &&
        plan.operation == operation &&
        !plan.includesNote &&
        plan.excerpts == 1 &&
        plan.needs.isEmpty &&
        plan.supportsSaving &&
        plan.compares == null &&
        !plan.comparable &&
        plan.cached == null &&
        page != null &&
        _single(page, source, plan.through) &&
        page.preparing &&
        page.blocks.isEmpty &&
        page.first == null &&
        page.person == null &&
        page.requested == null &&
        page.message == null &&
        page.withheld == 0 &&
        page.record.entries.every(
          (entry) =>
              entry.value == 0 ||
              entry.value is List && (entry.value as List).isEmpty,
        );
  }

  bool _single(StudyPage page, Json source, int? through) =>
      page.mode == 'explain' &&
      page.upTo == through &&
      page.chapter == null &&
      !page.cached &&
      page.session == null &&
      page.questions.isEmpty &&
      page.results.isEmpty &&
      const DeepCollectionEquality().equals(page.sources, [source]);

  bool verified(StudyPage page, Json source, int? through) {
    if (!_single(page, source, through) ||
        page.preparing ||
        !checkedStudy(page)) {
      return false;
    }
    final points = page.blocks.where((b) => b['ai'] == true).toList();
    if (points.any((b) {
      final text = b['text'] as String? ?? '';
      return !const {'Meaning', 'Detail'}.contains(b['kind']) ||
          !const DeepCollectionEquality().equals(b['sources'], [0]) ||
          text.trim().isEmpty ||
          text.length > 450 ||
          RegExp(r'[\p{Cc}\p{Cf}]', unicode: true).hasMatch(text);
    })) {
      return false;
    }
    if (points.length < 2) return true;
    final detail = points.last['text'] as String;
    return this == personal &&
        points.length == 2 &&
        points.first['kind'] == 'Meaning' &&
        points.last['kind'] == 'Detail' &&
        detail.length >= 4 &&
        detail.length <= 120 &&
        (source['quote'] as String).contains(detail);
  }
}

List<Choice> highlightChoices(Json data) {
  final input = data['highlightChoices'];
  if (data['bookPrivate'] == true ||
      input is! List ||
      input.isEmpty ||
      input.length > 32) {
    return const [];
  }
  final ids = <String>{}, labels = <String>{}, choices = <Choice>[];
  HighlightTarget? target;
  for (final item in input) {
    if (item case {'id': final String id, 'label': final String label}) {
      target ??= HighlightTarget.of(id);
      final choice = (id: id, label: label);
      if (target == null ||
          !target.accepts(choice) ||
          !ids.add(id) ||
          !labels.add(label)) {
        return const [];
      }
      choices.add(choice);
    } else {
      return const [];
    }
  }
  if (target == HighlightTarget.practice && choices.length != 1) {
    return const [];
  }
  return List.unmodifiable(choices);
}
