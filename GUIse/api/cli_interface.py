import subprocess

class command_executor():
    def run_command():
        result = subprocess.run(['ping', 'google.com'], capture_output=True, text=True)

        text = "Output:"
        text = text + result.stdout

        text = text + "Errors:"
        text = text + result.stderr
        return text