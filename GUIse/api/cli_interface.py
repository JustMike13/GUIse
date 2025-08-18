import subprocess
from .models import Script
import json

class command_executor():
    def run_command(pk):
        script = Script.objects.get(pk=pk)
        # return command.text
        command = script.text
        # result = subprocess.run(["mkdir", "GUIse_test_dir"], capture_output=True, text=True)
        result = subprocess.Popen(command, shell=True, stdout=subprocess.PIPE).stdout.read()
        # text = "Output:"
        # text = text + result.stdout

        # text = text + "Errors:"
        # text = text + result.stderr
        resultJson = {"Commnand": command, "Result": result}
        return resultJson