import os
import sys
import unittest
from unittest.mock import MagicMock, patch
from urllib.error import HTTPError, URLError
from urllib.request import Request

import setup_diary as setup


@patch.dict(os.environ, {}, clear=True)
class SetupTest(unittest.TestCase):
    def test_denial_prevents_package_download(self):
        for responses, expected in [
            ([HTTPError("", 401, "", {}, None)], 2),
            ([MagicMock(), HTTPError("", 403, "", {}, None)], 3),
            ([URLError("offline")], 4),
        ]:
            with patch.object(setup, "build_opener") as opener, patch("subprocess.call") as pip:
                opener.return_value.open.side_effect = responses
                self.assertEqual(setup.prepare(MagicMock(), "install", "hf_test"), expected)
                pip.assert_not_called()

    def test_redirect(self):
        request = Request("https://huggingface.co/test")
        request.add_unredirected_header("Authorization", "Bearer hf_test")
        for host, allowed in [("huggingface.co", True), ("example.org", False)]:
            redirected = setup.HubRedirect().redirect_request(
                request, None, 302, "", {}, f"https://{host}/file"
            )
            self.assertEqual(redirected.has_header("Authorization"), allowed)

    def test_reuse_and_save_only_after_loading(self):
        audio, hub = MagicMock(), MagicMock()
        modules = {"torch": MagicMock(), "pyannote.audio": audio, "huggingface_hub": hub}
        with patch.dict(sys.modules, modules), patch.object(setup, "check_access", return_value=0), patch("subprocess.call") as pip:
            audio.Pipeline.from_pretrained.side_effect = [None, object()]
            self.assertEqual(setup.prepare(MagicMock(), "reuse", "hf_test"), 7)
            hub.login.assert_not_called()
            self.assertEqual(setup.prepare(MagicMock(), "reuse", "hf_test"), 0)
            hub.login.assert_called_once_with(token="hf_test", add_to_git_credential=False)
            pip.assert_not_called()

    def test_environment_token_conflict(self):
        os.environ["HF_TOKEN"] = "hf_existing"
        self.assertEqual(setup.prepare(MagicMock(), "install", "hf_other"), 8)


if __name__ == "__main__":
    unittest.main()
