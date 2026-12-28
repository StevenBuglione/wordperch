import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/reading_models.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/intelligence/model_words.dart';

Map<String, Object> _account(String id, [String status = 'ready']) => {
  'id': 'account:$id',
  'label': id,
  'service': id,
  'destination': 'anthropic',
  'billing': 'claude-plan',
  'status': status,
  'tasks': readingTasks.toList(),
};

ModelSettings _settings(
  Map<String, Object> settings, [
  List<Map<String, Object>>? models,
]) => ModelSettings({
  'revision': 1,
  'settings': settings,
  'models': models ?? [_account('one'), _account('two')],
});

void main() {
  test('each choice says which preference won', () {
    final chosen = _settings({
      'defaultModel': 'account:two',
      'tasks': {'quiz': 'account:one', 'recap': 'auto', 'xray': 'source'},
    });
    expect(chosen.running('ask'), (
      model: chosen.find('account:two'),
      reason: ModelReason.chosenAsDefault,
      wanted: null,
    ));
    expect(chosen.running('quiz'), (
      model: chosen.find('account:one'),
      reason: ModelReason.chosenForTask,
      wanted: null,
    ));
    expect(chosen.running('recap').reason, ModelReason.automatic);
    expect(chosen.running('xray').reason, ModelReason.sourcesOnly);
    expect(
      _settings({}, []).running('ask').reason,
      ModelReason.nothingConnected,
    );
  });

  test('a book kept private is above every choice', () {
    final chosen = _settings({
      'defaultModel': 'account:two',
      'tasks': {'quiz': 'account:one'},
    });
    for (final task in readingTasks) {
      expect(chosen.running(task, bookKeptPrivate: true), (
        model: null,
        reason: ModelReason.bookKeptPrivate,
        wanted: null,
      ));
    }
  });

  test('a picked account that is gone never becomes another one', () {
    for (final models in [
      [_account('one')],
      [_account('one'), _account('two', 'needs_sign_in')],
      [_account('two', 'needs_sign_in')],
    ]) {
      final state = _settings({'defaultModel': 'account:two'}, models);
      expect(state.running('ask'), (
        model: null,
        reason: ModelReason.choiceUnavailable,
        wanted: 'account:two',
      ));
      expect(state.answering('ask'), isNull);
      expect(state.forget('ask'), {'defaultModel': 'auto'});
    }
    final task = _settings(
      {
        'defaultModel': 'account:one',
        'tasks': {'quiz': 'account:two', 'recap': 'account:one'},
      },
      [_account('one')],
    );
    expect(task.running('quiz').reason, ModelReason.choiceUnavailable);
    expect(task.running('ask').model?.id, 'account:one');
    expect(task.forget('quiz'), {
      'tasks': {'recap': 'account:one'},
    });
  });

  test('a picked account that is still starting is not missing', () {
    final state = _settings(
      {'defaultModel': 'account:two'},
      [_account('one'), _account('two', 'offline')],
    );
    expect(state.running('ask').reason, ModelReason.chosenAsDefault);
    expect(state.running('ask').model?.id, 'account:two');
  });

  test('connecting another account replaces no choice', () {
    final before = _settings(
      {'defaultModel': 'account:two'},
      [_account('two')],
    );
    final after = _settings(
      {'defaultModel': 'account:two'},
      [_account('one'), _account('two')],
    );
    expect(before.running('ask').model?.id, 'account:two');
    expect(after.running('ask').model?.id, 'account:two');
  });

  test('automatic goes on to the next connected account', () {
    final state = _settings({}, [
      _account('one', 'needs_sign_in'),
      _account('two'),
    ]);
    expect(state.running('ask').model?.id, 'account:two');
    expect(state.running('ask').reason, ModelReason.automatic);
  });

  test('tasks and choices of a model are named in both languages', () {
    const english = ReaderStrings('en'), spanish = ReaderStrings('es');
    for (final task in {
      ...readingTasks,
      'study_prompt',
      'chapter_summary',
      'conversation',
      'anything',
    }) {
      expect(taskName(english, task), isNotEmpty);
      if (task != 'xray') {
        expect(taskName(spanish, task), isNot(taskName(english, task)));
      }
    }
    final none = ModelSettings(const {});
    for (final id in ['auto', 'source', 'inherit', 'account:gone']) {
      expect(modelName(spanish, none, id), isNot(modelName(english, none, id)));
    }
    expect(modelName(english, none, 'account:gone'), 'Unavailable');
  });
}
