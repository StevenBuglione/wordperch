import '../../data/personal.dart';
import 'device_controller.dart';

String deviceStatus(DeviceController c) {
  final reply = c.value;
  if (c.busy == PersonalAction.connect) {
    if (c.cancelling) return 'Cancelling sign-in…';
    if (c.cancelFailed) {
      return 'Couldn’t confirm cancellation. Close the sign-in window or try Cancel again.';
    }
    return reply?.liveSample == false && c.accounts.sampleOnly
        ? 'Preparing your sample…'
        : 'Finish sign-in in your browser.';
  }
  if (c.busy == PersonalAction.revoke) {
    return c.accounts.sampleOnly && reply?.liveSample == false
        ? 'Ending practice…'
        : 'Revoking this session…';
  }
  if (c.busy == PersonalAction.remove) return 'Removing the key…';
  if (reply == null || c.busy?.model == false) return 'Checking this device…';
  if (reply.notice == 'UNAVAILABLE') {
    return 'The desktop link closed. Reopen WordPerch Personal to reconnect.';
  }
  if (reply.state == 'UNKNOWN') {
    return 'Can’t verify local storage. Unlock your device or keyring and try again.';
  }
  return switch (reply.notice) {
    'REVOKED' => 'Signed out. ChatGPT confirmed revocation of this session.',
    'CHECK_CHATGPT' =>
      reply.removable
          ? 'Sign-out was interrupted. Try again to revoke this session.'
          : 'Review access in ChatGPT. WordPerch couldn’t confirm revocation.',
    'LOCAL_ONLY' =>
      'Key removed from this device. Disable or delete it in OpenRouter to end provider access.',
    'CHECK_KEYS' =>
      'We couldn’t verify the key. Check OpenRouter and disable the matching WordPerch key if present.',
    'FAILED' =>
      'Couldn’t complete that action. Check your connection and try again.',
    'BUSY' => 'Another account change is in progress. Check again in a moment.',
    'CANCELLED' => 'Sign-in cancelled.',
    'MODEL_LIST_FAILED' when reply.state == 'SIGNED_OUT' =>
      'Your session ended. Sign in again to see models.',
    _ => switch (reply.state) {
      'EXPIRED' =>
        c.chat
            ? 'Your ChatGPT sign-in expired. Sign out and revoke, then connect again. Nothing from your books is sent until then.'
            : 'This key has expired. Remove it from this device before reconnecting.',
      'IDENTITY' =>
        'Signed in, but ChatGPT didn’t allow WordPerch to use your plan.',
      'PLAN' =>
        c.accounts.passages
            ? 'Choose a model, then use Explain with ChatGPT on a saved highlight. You approve each passage on this computer.'
            : 'Connected to your ChatGPT plan. Nothing from your books is sent until you choose a model and approve a passage.',
      'KEY' =>
        'Personal key saved on this device. Nothing from your books is sent with it yet.',
      _ =>
        c.chat
            ? 'Use your own ChatGPT plan. Eligible requests count toward your plan or credits.'
            : 'Creates a real personal key. Keep the \$0.01 limit with no reset. No credits will be spent here.',
    },
  };
}
