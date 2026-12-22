import 'package:collection/collection.dart';

import 'reading_models.dart';
import 'study_page.dart';
import 'wire_values.dart';

class StudyPlan {
  StudyPlan(Json data)
    : operation = data['operationId'] as String,
      preparation = data['preparationId'] as String,
      task = data['task'] as String,
      recipient = data['recipient'] as String,
      model = data['model'] as String?,
      destination = data['destination'] as String,
      billing = data['billing'] as String,
      through = data['throughChapter'] as int?,
      excerpts = data['excerpts'] as int? ?? 0,
      includesNote = data['includesNoteBody'] as bool? ?? false,
      needs = data['needs'] as List? ?? const [],
      preview = data['preview'] == null
          ? null
          : StudyPage.read(data['preview'] as Json),
      modelId = data['modelId'] as String?,
      supportsSaving = data['supportsSaving'] == true,
      cached = data['cachedModel'] as Json?,
      comparable = data['comparisonAllowed'] == true,
      compares = data['compareTo'] as String?,
      cost = data['cost'] as Json?,
      _confirmation = data['confirmation'] as String?;
  final String operation, preparation, task, recipient, destination, billing;
  final String? model, modelId, compares, _confirmation;
  final int? through;
  final int excerpts;
  final bool includesNote, supportsSaving, comparable;
  final List<dynamic> needs;
  final StudyPage? preview;
  final Json? cached, cost;
  String? get answeredBy =>
      modelId != null && model != null ? modelId : cached?['id'] as String?;
  String? get answerLabel =>
      modelId != null && model != null ? model : cached?['label'] as String?;
  bool get personal => modelId?.startsWith('account:') == true;
  bool get paid => personal && billing != 'none' && cost?['free'] != true;
  Json get identifiers => {
    'operationId': operation,
    'preparationId': preparation,
  };
  StudyPlan forReturn() => StudyPlan({
    ...identifiers,
    'throughChapter': through,
    'task': task,
    'modelId': modelId,
    'model': model,
    'billing': billing,
    'recipient': recipient,
    'destination': destination,
    'cachedModel': cached,
    'supportsSaving': supportsSaving,
    'comparisonAllowed': comparable,
    'compareTo': compares,
  });
  Json get approvedRun => {...identifiers, 'confirmation': ?_confirmation};
  bool _same(Json request) =>
      operation == request['operationId'] &&
      task == request['mode'] &&
      preparation.trim().isNotEmpty &&
      needs.isEmpty &&
      !includesNote;
  bool _matchesPreview(Json request) {
    final shown = preview;
    if (shown == null ||
        !shown.preparing ||
        shown.mode != task ||
        shown.upTo != through ||
        shown.sources.isEmpty ||
        shown.questions.isNotEmpty ||
        shown.generated) {
      return false;
    }
    return excerpts ==
        (task == 'explain' && (request['lens'] ?? 'meaning') != 'context'
            ? 1
            : shown.sources.length);
  }

  bool _local(Json request) {
    if (!_same(request) || billing != 'none' || _confirmation != null) {
      return false;
    }
    if (request['resumeOnly'] == true &&
        (task != 'quiz' ||
            request['restart'] == true ||
            destination != 'source')) {
      return false;
    }
    if (destination == 'source') {
      return recipient == 'WordPerch' &&
          model == null &&
          modelId == null &&
          excerpts == 0 &&
          preview == null;
    }
    return modelId?.startsWith('local:') == true &&
        {null, 'auto', modelId}.contains(request['choice']) &&
        destination == 'local' &&
        recipient == 'Ollama' &&
        model?.trim().isNotEmpty == true &&
        _matchesPreview(request);
  }

  bool _account(Json request) =>
      personal &&
      _same(request) &&
      _matchesPreview(request) &&
      _confirmation == null &&
      request['resumeOnly'] != true &&
      {null, 'auto', modelId}.contains(request['choice']) &&
      !{'source', 'local'}.contains(destination) &&
      recipient.trim().isNotEmpty &&
      model?.trim().isNotEmpty == true;

  bool automatic(Json request) =>
      request['compareTo'] == null &&
      compares == null &&
      (_local(request) || _account(request));
  bool comparison(
    Json request,
    StudyPlan original,
    StudyPage page,
    ReadingModel selected,
  ) {
    if (!original.comparable ||
        original.compares != null ||
        original.operation == operation ||
        original.operation != compares ||
        request['compareTo'] != compares ||
        !{'explain', 'recap'}.contains(task) ||
        original.task != task ||
        page.mode != task ||
        page.preparing ||
        !page.generated ||
        page.sources.isEmpty ||
        selected.id != request['choice'] ||
        original.answeredBy == null ||
        selected.id == original.answeredBy ||
        selected.id != answeredBy ||
        selected.label != answerLabel ||
        through != page.upTo ||
        !selected.supports(task)) {
      return false;
    }
    if (personal) {
      if (selected.server ||
          !_same(request) ||
          !_matchesPreview(request) ||
          modelId != request['choice'] ||
          recipient != selected.service ||
          destination != selected.destination ||
          billing != selected.billing ||
          model?.trim().isNotEmpty != true ||
          paid != (_confirmation != null) ||
          _confirmation?.trim().isEmpty == true ||
          (cost?['estimate'] as int? ?? 0) < 0 ||
          (cost?['ceiling'] as int? ?? 1) <= 0) {
        return false;
      }
    } else if (!selected.server || !_local(request)) {
      return false;
    }
    return destination == 'source'
        ? cached != null
        : const DeepCollectionEquality().equals(preview?.sources, page.sources);
  }

  bool restored(StudyPage page, String? quiz) {
    if (page.preparing ||
        page.mode != task ||
        page.upTo != through ||
        page.message != null) {
      return false;
    }
    if (task == 'quiz') {
      return quiz != null &&
          quiz.trim().isNotEmpty &&
          page.session == quiz &&
          page.questions.isNotEmpty &&
          page.results.isNotEmpty &&
          page.blocks.isEmpty;
    }
    return {'recap', 'explain'}.contains(task) &&
        quiz == null &&
        page.session == null &&
        page.blocks.isNotEmpty &&
        page.questions.isEmpty;
  }
}
