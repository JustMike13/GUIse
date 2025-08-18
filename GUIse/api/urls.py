from django.urls import path
from .views import get_scripts, create_script, run_command

urlpatterns = [
    path('scripts/', get_scripts, name='get_scripts'),
    path('scripts/create', create_script, name='create_script'),
    # path('scripts/run', run_command, name='run_command'),
    path('scripts/run/<int:pk>', run_command, name='run_command'),
]
