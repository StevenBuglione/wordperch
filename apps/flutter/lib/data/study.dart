import 'dart:async';

import 'package:collection/collection.dart';
import 'package:uuid/uuid.dart';

import '../domain/reading_models.dart';
import '../domain/study_page.dart';
import '../domain/study_plan.dart';
import '../domain/study_quality.dart';
import '../domain/highlight_target.dart';
import 'computer_links.dart';
import 'api.dart';
import 'study_frames.dart';

export '../domain/study_page.dart';
export '../domain/study_plan.dart';
export '../domain/study_quality.dart' show checkedStudy;

const _conflict = ApiFailure(409, 'intelligence_conflict');
const _approval = ApiFailure(409, 'intelligence_confirmation_required');
bool missingStudyRoute(ApiFailure e) =>
    {404, 405}.contains(e.status) &&
    {
      'not_found',
      'http_404',
      'http_405',
      'method_not_allowed',
    }.contains(e.code);

class Study {
  const Study(this.api, this.reader, this.book);
  final Api api;
  final String reader, book;
  Map<String, String> get _path => {'id': book};
  StudyRun start() => StudyRun._(this);
  Future<Json> scopes() =>
      api.get(Operation.readerRecapScopes, path: _path, reader: reader);
  Future<String> save(StudyPlan plan, int block, String format) async {
    final result = await api.get(
      Operation.readerSaveParagraph,
      reader: reader,
      path: _path,
      body: {'operationId': plan.operation, 'block': block, 'format': format},
    );
    return result['noteId'] as String;
  }

  Future<StudyPage> restore(
    StudyPlan plan, {
    String? quiz,
    StudyPage? original,
  }) async {
    final page = StudyPage.read(
      await api.get(
        Operation.readerStudyRestore,
        reader: reader,
        path: _path,
        body: plan.identifiers,
      ),
    );
    if (!plan.restored(page, quiz)) throw _conflict;
    if (original != null) _checkComparison(original, page);
    return page;
  }

  Future<StudyPage> restoreHighlight(StudyPlan plan, Json source) async {
    final choice = (id: plan.modelId ?? '', label: plan.model ?? '');
    final target = HighlightTarget.of(choice.id);
    if (api.isDisplay ||
        target == null ||
        !target.matches(plan, choice, source)) {
      throw _conflict;
    }
    final result = await restore(plan);
    if (!target.verified(result, source, plan.through)) throw _conflict;
    return result;
  }

  Future<StudyPage> progress() =>
      _stream(Operation.readerStudy, {'mode': 'progress'});
  Future<StudyPage> grade(String session, int index, List<int> picks) async {
    final graded = await _stream(Operation.readerStudy, {
      'mode': 'grade',
      'session': session,
      'index': index,
      'picks': picks,
    });
    if (graded.session != session || graded.results.length <= index) {
      throw _conflict;
    }
    return graded;
  }

  Future<StudyPage> _stream(
    Operation route,
    Json body, {
    void Function(StudyPage)? preview,
    Completer<void>? cancel,
  }) async {
    final frames = StudyFrames(preview);
    await api.call(
      route,
      reader: reader,
      path: _path,
      body: body,
      cancellation: cancel,
      onChunk: frames.add,
      requestTimeout: const Duration(seconds: 90),
    );
    return frames.finish();
  }
}

void _checkComparison(StudyPage original, StudyPage page) {
  if (page.mode != original.mode ||
      page.upTo != original.upTo ||
      page.chapter != original.chapter ||
      !page.generated ||
      !checkedStudy(page) ||
      !const DeepCollectionEquality().equals(original.sources, page.sources)) {
    throw _conflict;
  }
}

/// One explicit action owns one operation ID. An interrupted stream may be
/// reattached once to that same operation after checking its server status.
class StudyRun {
  StudyRun._(this._study);
  final Study _study;
  final id = const Uuid().v4();
  final _cancel = Completer<void>();
  bool _started = false, _finished = false;
  // Only pre-Study servers may fall through. A request that had a plan,
  // delivered even one preview, or was cancelled has already been served.
  bool _unserved = false;
  bool get unserved => _unserved && !stopped;

  Future<void>? _cancelling;
  StudyPlan? _plan;
  StudyPlan? get plan => _plan;
  bool get stopped => _cancel.isCompleted;

  Future<StudyPage> read(
    Json request, {
    void Function(StudyPage)? preview,
  }) async {
    if (request['resumeOnly'] == true &&
        (request['mode'] != 'quiz' ||
            request['choice'] != 'source' ||
            request['restart'] == true)) {
      throw _conflict;
    }
    final choice = request['choice'] as String?;
    if (request['compareTo'] != null ||
        choice != null &&
            RegExp(
              r'^(practice|notes-sample|notes-chatgpt|passage-plan):',
            ).hasMatch(choice)) {
      throw _approval;
    }
    final body = {...request, 'operationId': id};
    return _execute(
      body,
      (p) => p.automatic(body),
      preview: preview,
      legacy: request['resumeOnly'] != true,
    );
  }

  Future<StudyPage> highlight(String note, Json source, Choice choice) async {
    final route = HighlightTarget.of(choice.id);
    if (_study.api.isDisplay ||
        note.isEmpty ||
        route == null ||
        !route.accepts(choice) ||
        route.fixed && source['quote'] != samplePassage) {
      throw _approval;
    }
    final page = await _execute({
      'mode': 'explain',
      'noteId': note,
      'choice': choice.id,
      'operationId': id,
    }, (plan) => route.approves(plan, choice, source, id));
    if (!route.verified(page, source, _plan!.through)) throw _conflict;
    return page;
  }

  Future<StudyPage> compare(
    Json request,
    StudyPlan original,
    StudyPage first,
    ReadingModel selected, {
    required Future<bool> Function(StudyPlan) confirm,
  }) async {
    if (!original.comparable ||
        request['compareTo'] != null ||
        !{'explain', 'recap'}.contains(request['mode']) ||
        original.operation == id) {
      throw _approval;
    }
    final next = {
      ...request,
      'choice': selected.id,
      'operationId': id,
      'compareTo': original.operation,
    };
    final page = await _execute(
      next,
      (p) async =>
          p.comparison(next, original, first, selected) &&
          (!p.paid || await confirm(p)),
    );
    _checkComparison(first, page);
    return page;
  }

  Future<StudyPage> _execute(
    Json body,
    FutureOr<bool> Function(StudyPlan) approve, {
    void Function(StudyPage)? preview,
    bool legacy = false,
  }) async {
    if (_started || !{'explain', 'recap', 'quiz'}.contains(body['mode'])) {
      throw _conflict;
    }
    _started = true;
    var prepared = false;
    try {
      if (stopped) throw const ApiFailure(0, 'cancelled');
      final Json data;
      try {
        data = (await _study.api.call(
          Operation.readerStudyPrepare,
          reader: _study.reader,
          path: _study._path,
          body: body,
          cancellation: _cancel,
        )).object;
      } on ApiFailure catch (e) {
        if (stopped || !legacy || !missingStudyRoute(e)) rethrow;
        var seen = false;
        try {
          return await _study._stream(
            Operation.readerStudy,
            body,
            preview: (frame) {
              seen = true;
              preview?.call(frame);
            },
            cancel: _cancel,
          );
        } on ApiFailure catch (failure) {
          _unserved = !seen && !stopped && missingStudyRoute(failure);
          rethrow;
        }
      }
      prepared = true;
      final candidate = StudyPlan(data);
      if (stopped || !await approve(candidate) || stopped) throw _approval;
      _plan = candidate;
      if (candidate.preview != null) preview?.call(candidate.preview!);
      Future<StudyPage> run() {
        if (stopped) throw const ApiFailure(0, 'cancelled');
        return _study._stream(
          Operation.readerStudyRun,
          candidate.approvedRun,
          preview: preview,
          cancel: _cancel,
        );
      }

      StudyPage page;
      try {
        page = await run();
      } on ApiFailure catch (e) {
        if (stopped ||
            !{'incomplete_study', 'network', 'timeout'}.contains(e.code) ||
            e.status != 0) {
          rethrow;
        }
        final status = await _study.api.get(
          Operation.connectorOperation,
          path: {'id': id},
          reader: _study.reader,
        );
        if (status['operation'] != id ||
            !{'running', 'completed'}.contains(status['status'])) {
          rethrow;
        }
        page = await run();
      }
      if (body['resumeOnly'] == true && !page.resumable) throw _conflict;
      _finished = true;
      return page;
    } on ApiFailure catch (e) {
      if (prepared && {404, 405}.contains(e.status)) throw _conflict;
      rethrow;
    } on TypeError {
      throw const ApiFailure(422, 'study_unchecked');
    } finally {
      if (prepared && !_finished) await cancel();
      _finished = true;
    }
  }

  Future<void> cancel() async {
    if (_finished) return;
    if (!stopped) _cancel.complete();
    if (_started) await (_cancelling ??= _stop());
  }

  Future<void> _stop() async {
    try {
      await _study.api.call(
        Operation.cancelConnectorOperation,
        path: {'id': id},
        reader: _study.reader,
        requestTimeout: const Duration(seconds: 2),
      );
    } on ApiFailure {
      // A disconnected server also expires abandoned preparations.
    }
  }
}
