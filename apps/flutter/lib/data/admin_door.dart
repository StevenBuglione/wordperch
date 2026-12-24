import 'dart:convert';

import 'package:crypto/crypto.dart';

import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart';
import 'biometrics.dart';

export 'api/models.g.dart'
    show
        AdminAccess,
        AdminApproval,
        AdminApprovalRequest,
        AdminApprovalStatus,
        TrustedAdminDevice,
        TrustedAdminDevices;

enum NewAdminResult { ready, withPassword, needsBiometrics }

enum DoorResult { opened, needsPassword, wrongPassword, locked, notTrusted }

typedef NewPassword = ({DoorResult outcome, String? code});

class AdminDoor {
  AdminDoor(this.api, {Biometrics? biometrics})
    : biometrics = biometrics ?? deviceBiometrics();
  final Api api;
  final Biometrics biometrics;
  late final _calls = ApiCalls(api);
  bool _trusted = false;
  String get secretName =>
      'admin.${sha256.convert(utf8.encode(api.server.toString()))}';

  Future<BiometricKind> kind() => biometrics.available();

  Future<AdminAccess?> access() async {
    if (api.isDisplay) return null;
    final reply = await api.call(
      Operation.adminAccess,
      allow: const {401, 403, 404},
    );
    return reply.status == 200 ? AdminAccess.fromJson(reply.object) : null;
  }

  Future<DoorResult> openHere(AdminAccess access, String reason) async {
    if (!access.trusted) return DoorResult.notTrusted;
    if (!access.deviceSecret) return DoorResult.needsPassword;
    final secret = await biometrics.release(secretName, reason);
    if (secret == null) return DoorResult.needsPassword;
    final result = await _open(AdminOpenRequest(deviceSecret: secret));
    if (result.outcome != DoorResult.wrongPassword) return result.outcome;
    await biometrics.forget(secretName);
    return DoorResult.needsPassword;
  }

  Future<DoorResult?> reopen(
    String reason,
    Future<String?> Function() password,
  ) async {
    final held = await access();
    if (held == null) return DoorResult.notTrusted;
    if (held.open) return DoorResult.opened;
    final result = await openHere(held, reason);
    if (result != DoorResult.needsPassword || !held.password) return result;
    final given = await password();
    return given == null ? null : openWithPassword(given);
  }

  Future<DoorResult> openWithPassword(String password) async {
    final renew = await kind() != BiometricKind.none;
    final result = await _open(
      AdminOpenRequest(
        password: password,
        newDeviceSecret: renew ? true : null,
      ),
    );
    await _keep(result.secret);
    return result.outcome;
  }

  Future<({DoorResult outcome, String? secret})> _open(
    AdminOpenRequest body,
  ) async {
    try {
      final opened = await _calls.openAdmin(body: body);
      return (outcome: DoorResult.opened, secret: opened.deviceSecret);
    } on ApiFailure catch (e) {
      final outcome = switch (e.code) {
        'admin_proof_rejected' => DoorResult.wrongPassword,
        'admin_locked' || 'request_rate_limited' => DoorResult.locked,
        'admin_device_not_trusted' => DoorResult.notTrusted,
        _ => null,
      };
      if (outcome == null) rethrow;
      return (outcome: outcome, secret: null);
    }
  }

  Future<bool> _keep(String? secret) async {
    if (secret == null) return true;
    try {
      await biometrics.keep(secretName, secret);
      return true;
    } on Object catch (_) {
      return false;
    }
  }

  Future<bool> link(String password) async {
    final secret = await kind() != BiometricKind.none;
    final linked = await _calls.linkAdminAccount(
      body: AdminTrustRequest(password: password, deviceSecret: secret),
    );
    return _keep(linked.deviceSecret);
  }

  Future<NewAdminResult> linkAfterCode({required bool password}) async {
    final secret = await kind() != BiometricKind.none;
    if (!secret && !password) return NewAdminResult.needsBiometrics;
    final linked = await _calls.linkAdminAccount(
      body: AdminTrustRequest(afterCode: true, deviceSecret: secret),
    );
    if (secret && await _keep(linked.deviceSecret)) return NewAdminResult.ready;
    if (password) return NewAdminResult.withPassword;
    await unlink();
    return NewAdminResult.needsBiometrics;
  }

  Future<String> createAccount(
    String username,
    String password, {
    required bool afterCode,
  }) async {
    final created = await _calls.createAdminAccount(
      body: AdminAccountRequest(
        username: username,
        password: password,
        afterCode: afterCode ? true : null,
        deviceSecret: await kind() != BiometricKind.none,
      ),
    );
    await _keep(created.deviceSecret);
    return created.recoveryCode;
  }

  Future<NewPassword> choosePasswordHere(String password, String reason) async {
    final secret = await biometrics.release(secretName, reason);
    if (secret == null) return (outcome: DoorResult.needsPassword, code: null);
    final chosen = await _choose(
      NewPasswordRequest(newPassword: password, deviceSecret: secret),
    );
    if (chosen.outcome == DoorResult.wrongPassword) {
      await biometrics.forget(secretName);
    }
    return chosen;
  }

  Future<NewPassword> changePassword(String current, String password) =>
      _choose(NewPasswordRequest(newPassword: password, password: current));

  Future<NewPassword> _choose(NewPasswordRequest body) async {
    try {
      final made = await _calls.choosePassword(body: body);
      return (outcome: DoorResult.opened, code: made.recoveryCode);
    } on ApiFailure catch (e) {
      return switch (e.code) {
        'admin_proof_rejected' => (
          outcome: DoorResult.wrongPassword,
          code: null,
        ),
        'admin_locked' ||
        'request_rate_limited' => (outcome: DoorResult.locked, code: null),
        'admin_device_not_trusted' => (
          outcome: DoorResult.notTrusted,
          code: null,
        ),
        _ => throw e,
      };
    }
  }

  Future<void> unlink() async {
    await _calls.unlinkAdminAccount();
    await biometrics.forget(secretName);
  }

  Future<AdminApproval> ask() => _calls.askForAdmin();

  Future<bool> finish(String id) async {
    final secret = await kind() != BiometricKind.none;
    final trusted = await _calls.finishAdminRequest(
      body: AdminApprovalFinish(id: id, deviceSecret: secret),
    );
    return _keep(trusted.deviceSecret);
  }

  Future<List<AdminApprovalRequest>?> requests() async {
    if (!_trusted) _trusted = (await access())?.trusted ?? false;
    if (!_trusted) return null;
    final reply = await api.call(
      Operation.adminRequests,
      allow: const {401, 403, 404},
    );
    _trusted = reply.status == 200;
    return _trusted
        ? AdminApprovalRequests.fromJson(reply.object).requests
        : null;
  }

  Future<DoorResult> approveHere(String id, String reason) async {
    final secret = await biometrics.release(secretName, reason);
    return secret == null
        ? DoorResult.needsPassword
        : _approve(
            id,
            AdminDecision(
              decision: AdminDecisionChoice.approve,
              deviceSecret: secret,
            ),
          );
  }

  Future<DoorResult> approveWithPassword(String id, String password) =>
      _approve(
        id,
        AdminDecision(
          decision: AdminDecisionChoice.approve,
          password: password,
        ),
      );

  Future<DoorResult> _approve(String id, AdminDecision decision) async {
    try {
      await _calls.answerAdminRequest(id: id, body: decision);
      return DoorResult.opened;
    } on ApiFailure catch (e) {
      return switch (e.code) {
        'admin_proof_rejected' when decision.password == null =>
          DoorResult.needsPassword,
        'admin_proof_rejected' => DoorResult.wrongPassword,
        'admin_locked' || 'request_rate_limited' => DoorResult.locked,
        'admin_device_not_trusted' => DoorResult.notTrusted,
        _ => throw e,
      };
    }
  }

  Future<void> signOutAsker(String id) => _calls.answerAdminRequest(
    id: id,
    body: const AdminDecision(decision: AdminDecisionChoice.signOut),
  );

  Future<TrustedAdminDevices> trusted() => _calls.adminTrustedDevices();
  Future<void> distrust(TrustedAdminDevice device) async {
    await _calls.adminDistrustDevice(id: device.id);
    if (device.current) await biometrics.forget(secretName);
  }
}
