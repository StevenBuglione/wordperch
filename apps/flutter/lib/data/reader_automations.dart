import 'api.dart';
import 'discovery.dart' show items;

class AutomationSummary {
  AutomationSummary(Json result)
    : targets = items(result, 'targets'),
      entries = items(result, 'automations');
  final List<Json> targets, entries;
}

/// Use the server's offered targets for this reader. In particular, a plugin
/// may offer several hooks with different event sets.
class ReaderAutomations {
  const ReaderAutomations(this.api);
  final Api api;
  Future<AutomationSummary> load() async =>
      AutomationSummary(await api.get(Operation.automationsList));
  Future<String?> create(
    Json target,
    String name,
    Iterable<String> events,
    String detail,
  ) async {
    final result = await api.get(
      Operation.automationCreate,
      body: {
        'target': target['target'],
        'label': name,
        'events': events.toList(),
        if (target['target'] == 'webhook') 'url': detail,
        if (target['target'] == 'markdown') 'folder': detail,
        if (target['target'] == 'readwise') 'token': detail,
        'plugin': ?target['plugin'],
        'hook': ?target['hook'],
      },
    );
    return result['secret'] as String?;
  }

  Future<AutomationSummary> _write(
    String id,
    Operation action, [
    Json? body,
  ]) async {
    await api.call(action, path: {'id': id}, body: body);
    return load();
  }

  Future<AutomationSummary> retry(String id) =>
      _write(id, Operation.automationRetry);
  Future<AutomationSummary> pause(String id, bool value) =>
      _write(id, Operation.automationChange, {'paused': value});
  Future<AutomationSummary> remove(String id) =>
      _write(id, Operation.automationDelete);
  Future<Json> test(String id) =>
      api.get(Operation.automationTest, path: {'id': id});
  Future<List<Json>> recent(String id) async => items(
    await api.get(Operation.automationDeliveries, path: {'id': id}),
    'deliveries',
  ).take(10).toList();
}
