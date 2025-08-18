from django.db import models

# Create your models here.
class Script(models.Model):
    text = models.CharField()
    file_path = models.CharField()

    def __str__(self):
        return self.text