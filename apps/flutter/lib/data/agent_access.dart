import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' show AgentApproval, AgentCode, AgentRequest;
import 'workings.dart';

class AgentReview extends Workings {
  AgentReview(Api api) : _calls = ApiCalls(api);
  final ApiCalls _calls;

  Future<bool> review(
    String code,
    Future<void> Function(AgentRequest agent) decide,
  ) => run(
    () async =>
        decide(await _calls.reviewAgentAccess(body: AgentCode(code: code))),
  );
}

class AgentDecision extends Workings {
  AgentDecision(Api api, this.agent, this.code) : _calls = ApiCalls(api);
  final ApiCalls _calls;
  final AgentRequest agent;
  final String code;
  bool decided = false;

  Future<bool> allow({required int days}) => _decide(
    () => _calls.approveAgentAccess(
      id: agent.id,
      body: AgentApproval(code: code, expiresInDays: days),
    ),
  );

  Future<bool> refuse() => _decide(
    () => _calls.refuseAgentAccess(
      id: agent.id,
      body: AgentCode(code: code),
    ),
  );

  Future<bool> _decide(Future<void> Function() answer) async {
    if (decided) return false;
    return run(() async {
      await answer();
      decided = true;
    });
  }
}
