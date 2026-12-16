import 'discovery.dart' show items;
import 'package:uuid/uuid.dart';
import 'api.dart';

const samplePassage = 'Mara left the old iron key with Jory by the river.';

typedef Choice = ({String id, String label});
typedef LinkCode = ({String code, String? confirmation, String kind});
typedef Offer = ({String code, String target, String operation});

class Sample {
  Sample(Json value)
    : operation = value['operation'] as String,
      status = value['status'] as String,
      answer = value['answer'] as String?;
  final String operation, status;
  final String? answer;
  bool get pending => status == 'pending' || status == 'claimed';
}

class LinkedComputer {
  LinkedComputer(Json v)
    : id = v['id'] as String,
      kind = v['kind'] as String? ?? 'demo',
      online = v['online'] == true,
      closed = v['closed'] == true,
      choices = [
        for (final c in items(v, 'choices'))
          (id: c['id'] as String, label: c['label'] as String),
      ],
      trial = v['trial'] is Json ? Sample(v['trial'] as Json) : null,
      _offer = v['handoff'] as Json?;
  LinkedComputer._trial(LinkedComputer old, Sample result)
    : id = old.id,
      kind = old.kind,
      online = old.online,
      closed = old.closed,
      choices = old.choices,
      trial = result,
      _offer = old._offer;
  LinkedComputer withTrial(Sample result) =>
      LinkedComputer._trial(this, result);
  final String id, kind;
  final bool online, closed;
  final List<Choice> choices;
  final Sample? trial;
  final Json? _offer;
  bool get simulation => kind == 'chatgpt-fixture';
  bool get personal => simulation || kind == 'chatgpt-lab';
  bool get highlight => kind == 'highlight-practice';
  Offer? get offer {
    final h = _offer;
    if (!simulation || h == null) return null;
    final code = h['code'], target = h['target'], op = h['operation'];
    if (code is! String ||
        !RegExp(r'^[0-9]{6}$').hasMatch(code) ||
        target is! String ||
        !const {'Reader', 'TV'}.contains(target) ||
        op is! String ||
        trial != null && trial!.operation != op) {
      return null;
    }
    return (code: code, target: target, operation: op);
  }
}

class ComputerLinks {
  const ComputerLinks(this.api, this.reader);
  final Api api;
  final String reader;

  Future<Reply> _send(Operation op, {Json? body, String? id}) {
    if (api.isDisplay) throw const ApiFailure(403, 'reader_only');
    return api.call(
      op,
      reader: reader,
      body: body,
      path: id == null ? const {} : {'id': id},
    );
  }

  Future<List<LinkedComputer>> devices() async => (await _send(
    Operation.connectorDevices,
  )).objects.map(LinkedComputer.new).toList();

  Future<LinkCode> pairing({bool start = false}) async {
    final v = (await _send(
      start ? Operation.startConnector : Operation.connectorStatus,
    )).object;
    return (
      code: v['code'] as String,
      confirmation: v['confirmation'] as String?,
      kind: v['kind'] as String? ?? 'demo',
    );
  }

  Future<void> cancel(LinkCode link) async {
    await _send(Operation.cancelConnectorPairing, body: {'code': link.code});
  }

  Future<LinkedComputer> confirm(LinkCode link) async => LinkedComputer(
    (await _send(
      Operation.confirmConnector,
      body: {'code': link.code, 'confirmation': link.confirmation!},
    )).object,
  );
  Future<void> disconnect(String id) async {
    await _send(Operation.disconnectConnector, id: id);
  }

  Future<void> review(Offer offer, Choice? choice) async {
    await _send(
      Operation.reviewCompanionRequest,
      body: {
        'operation': offer.operation,
        'code': offer.code,
        if (choice != null) 'model': choice.id,
      },
    );
  }

  Future<Sample> request(LinkedComputer device, {Choice? choice}) async {
    final id = const Uuid().v4();
    if (choice == null
        ? device.kind != 'demo'
        : !device.personal || !device.choices.contains(choice)) {
      throw const ApiFailure(409, 'invalid_device');
    }
    final response = await _send(
      choice == null ? Operation.connectorDemo : Operation.connectorPlanTrial,
      body: {
        'operation': id,
        'device': device.id,
        if (choice != null) ...{'kind': device.kind, 'model': choice.id},
      },
    );
    return _sample(response, id);
  }

  Future<Sample> progress(String id, {bool cancel = false}) async => _sample(
    await _send(
      cancel
          ? Operation.cancelConnectorOperation
          : Operation.connectorOperation,
      id: id,
    ),
    id,
  );
  Sample _sample(Reply reply, String expected) {
    final result = Sample(reply.object);
    if (result.operation != expected) {
      throw const ApiFailure(409, 'invalid_operation');
    }
    return result;
  }
}
